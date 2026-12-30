//! A script's nodes as Recite blocks.
//!
//! A Recite choice only jumps, so what an option says before the dialogue carries on becomes a
//! block of its own, and so does whatever comes after a group of options like that.
use std::collections::VecDeque;

use super::syntax::{Node, Problem, SourceLine, Statement, StatementKind};
use super::todo::todo;
use super::{Project, provenance, values};
use crate::ImportError;
use crate::dialogue::statements::{Statement as Record, Target};
use crate::dialogue::values::Metadata;
use crate::dialogue::{BlockRecord, Origin};
use crate::names::FileIndex;

/// Where a node is.
#[derive(Clone, Copy)]
pub(super) struct Place<'a> {
    pub(super) file: FileIndex,
    pub(super) source_id: &'a str,
}

#[derive(Default)]
pub(super) struct Lowered<'s> {
    pub(super) blocks: Vec<BlockRecord<'static>>,
    /// What's left to convert.
    pub(super) problems: Vec<Problem<'s>>,
    pub(super) losses: Vec<Problem<'s>>,
    /// Names that change, which can be the same for many lines.
    pub(super) changes: Vec<Problem<'s>>,
}

/// Where the dialogue goes after some statements.
#[derive(Clone)]
pub(super) enum Next {
    /// To whatever is written after them.
    Following,
    To(Target<'static>),
}

pub(super) fn node<'n, 's>(
    project: &'n mut Project<'_>,
    place: Place<'n>,
    id: String,
    node: &'n Node<'s>,
) -> Result<Lowered<'s>, ImportError> {
    let mut lowering = Lowering {
        project,
        place,
        node: id.clone(),
        lines: &node.lines,
        waiting: VecDeque::new(),
        lowered: Lowered::default(),
    };
    let mut metadata = Metadata::new();
    for header in &node.headers {
        if header.value.is_empty() {
            continue;
        }
        let schema = lowering.project.types;
        if !values::add_metadata(&mut metadata, &header.key, &header.value, schema) {
            let detail = format!(
                "Recite can't use the header `{}`. Give it another name.",
                header.at.text.trim()
            );
            lowering.loss(header.at, detail);
        }
    }
    let statements = lowering.statements(&node.body, &Next::To(None))?;
    let mut block = block_of(id, place, node, statements)?;
    block.metadata = metadata;
    lowering.lowered.blocks.push(block);
    while let Some(Waiting {
        id,
        origin,
        statements,
        next,
    }) = lowering.waiting.pop_front()
    {
        let statements = lowering.statements(statements, &next)?;
        lowering.lowered.blocks.push(BlockRecord {
            id: id.into(),
            default: false,
            speaker: None,
            metadata: Metadata::new(),
            statements,
            origin,
        });
    }
    Ok(lowering.lowered)
}

/// A block for a node with no way to tell what's in it, so that what leads to it still can.
pub(super) fn unread(
    id: String,
    place: Place<'_>,
    node: &Node<'_>,
) -> Result<BlockRecord<'static>, ImportError> {
    let todo = todo(place, &node.lines)?;
    let end = Record::Jump { target: None };
    block_of(id, place, node, vec![todo, end])
}

pub(super) fn block_of(
    id: String,
    place: Place<'_>,
    node: &Node<'_>,
    statements: Vec<Record<'static>>,
) -> Result<BlockRecord<'static>, ImportError> {
    Ok(BlockRecord {
        id: id.into(),
        default: false,
        speaker: None,
        metadata: Metadata::new(),
        statements,
        origin: Origin::Text {
            provenance: provenance(place.source_id, &[node.at])?,
            original_id: Some(node.title.to_string()),
        },
    })
}

/// Statements that need a block of their own.
struct Waiting<'n, 's> {
    id: String,
    origin: Origin,
    statements: &'n [Statement<'s>],
    next: Next,
}

pub(super) struct Lowering<'n, 'p, 's> {
    pub(super) project: &'n mut Project<'p>,
    pub(super) place: Place<'n>,
    /// The node's block.
    node: String,
    pub(super) lines: &'n [SourceLine<'s>],
    waiting: VecDeque<Waiting<'n, 's>>,
    pub(super) lowered: Lowered<'s>,
}

impl<'n, 's> Lowering<'n, '_, 's> {
    /// Reports `statements`, which come after the dialogue has gone somewhere else.
    pub(super) fn unreachable(&mut self, statements: &[Statement<'s>]) {
        let mut left_out = statements
            .iter()
            .filter(|statement| !statement.is_comment());
        if let Some(first) = left_out.next() {
            let last = left_out.next_back().unwrap_or(first).last;
            self.unreachable_lines(first.at, last);
        }
    }

    pub(super) fn unreachable_lines(&mut self, first: SourceLine<'s>, last: SourceLine<'s>) {
        let (start, end) = (first.line_number, last.line_number);
        if start == end {
            self.loss(first, "Nothing leads here, so it's left out.");
        } else {
            let detail = format!("Nothing leads to lines {start} to {end}, so they're left out.");
            self.loss(first, detail);
        }
    }

    pub(super) fn problem(
        &mut self,
        at: SourceLine<'s>,
        detail: impl Into<crate::guidance::Advice>,
    ) {
        self.lowered.problems.push(Problem::new(at, detail));
    }

    pub(super) fn loss(&mut self, at: SourceLine<'s>, detail: impl Into<crate::guidance::Advice>) {
        self.lowered.losses.push(Problem::new(at, detail));
    }

    pub(super) fn change(&mut self, at: SourceLine<'s>, detail: String) {
        self.lowered.changes.push(Problem::new(at, detail));
    }

    /// `next` is only [`Next::Following`] when no option in `statements` carries on.
    pub(super) fn statements(
        &mut self,
        statements: &'n [Statement<'s>],
        next: &Next,
    ) -> Result<Vec<Record<'static>>, ImportError> {
        let mut records = Vec::new();
        for (index, statement) in statements.iter().enumerate() {
            let rest = &statements[index + 1..];
            if let StatementKind::Label(title) = &statement.kind {
                let target = Some(self.labelled(statement.at, title, rest, next)?.into());
                records.push(Record::Jump { target });
                return Ok(records);
            }
            if statement.completes_in_option() {
                let is_last = rest.iter().all(Statement::is_comment);
                let next = if is_last {
                    next.clone()
                } else {
                    Next::To(Some(self.block(rest, next)?.into()))
                };
                let is_converted = self.statement(statement, &next, &mut records)?;
                if is_last {
                    records.extend(comments(rest));
                }
                let is_passed = match &statement.kind {
                    StatementKind::If(branches) => {
                        branches.iter().all(|branch| branch.condition.is_some())
                    }
                    _ => false,
                };
                if is_passed || !is_converted {
                    go(&mut records, &next);
                }
                return Ok(records);
            }
            let is_converted = self.statement(statement, &Next::Following, &mut records)?;
            if !statement.completes() {
                if !is_converted {
                    records.push(Record::Jump { target: None });
                }
                records.extend(self.after_jump(rest, next)?);
                return Ok(records);
            }
        }
        go(&mut records, next);
        Ok(records)
    }

    /// What follows a jump, where only a label can be reached. Returns the comments before that.
    pub(super) fn after_jump(
        &mut self,
        rest: &'n [Statement<'s>],
        next: &Next,
    ) -> Result<impl Iterator<Item = Record<'static>> + use<'n, 's>, ImportError> {
        let label = rest
            .iter()
            .position(|statement| matches!(statement.kind, StatementKind::Label(_)));
        let left_out = &rest[..label.unwrap_or(rest.len())];
        self.unreachable(left_out);
        self.keep_labels(rest, next)?;
        Ok(comments(left_out))
    }

    /// Gives `statements` a block of their own, and returns its ID.
    pub(super) fn block(
        &mut self,
        statements: &'n [Statement<'s>],
        next: &Next,
    ) -> Result<String, ImportError> {
        if let Some((
            Statement {
                kind: StatementKind::Label(title),
                at,
                ..
            },
            rest,
        )) = statements.split_first()
        {
            return self.labelled(*at, title, rest, next);
        }
        let id = self.project.blocks.unused(&self.node);
        self.waiting.push_back(Waiting {
            id: id.clone(),
            origin: Origin::Added,
            statements,
            next: next.clone(),
        });
        Ok(id)
    }

    /// Gives the block that a label names what follows it.
    fn labelled(
        &mut self,
        at: SourceLine<'s>,
        title: &str,
        statements: &'n [Statement<'s>],
        next: &Next,
    ) -> Result<String, ImportError> {
        let id = self.project.blocks.local(self.place.file, title);
        self.waiting.push_back(Waiting {
            id: id.clone(),
            origin: Origin::Text {
                provenance: provenance(self.place.source_id, &[at])?,
                original_id: Some(title.to_owned()),
            },
            statements,
            next: next.clone(),
        });
        Ok(id)
    }

    pub(super) fn target(&mut self, at: SourceLine<'s>, title: &str) -> Target<'static> {
        match self.project.blocks.resolve(self.place.file, title) {
            Ok(Some(block)) => return Some(block.into()),
            Ok(None) => self.problem(
                at,
                format!("No {} is called `{title}`.", self.project.tool.node),
            ),
            Err(ambiguous) => self.problem(at, ambiguous.detail(title)),
        }
        None
    }
}

fn comments<'n, 's>(
    statements: &'n [Statement<'s>],
) -> impl Iterator<Item = Record<'static>> + use<'n, 's> {
    statements
        .iter()
        .filter_map(Statement::comment)
        .map(comment)
}

fn go(records: &mut Vec<Record<'static>>, next: &Next) {
    if let Next::To(target) = next {
        records.push(Record::Jump {
            target: target.clone(),
        });
    }
}

pub(super) fn comment(text: &str) -> Record<'static> {
    Record::Comment {
        text: text.to_owned().into(),
    }
}
