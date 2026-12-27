//! A script's nodes as Recite blocks.
//!
//! A Recite choice only jumps, so what an option says before the dialogue carries on becomes a
//! block of its own, and so does whatever comes after a group of options like that.
use std::borrow::Cow;
use std::collections::VecDeque;

use super::syntax::{Node, Problem, SourceLine, Statement, StatementKind};
use super::todo::todo;
use super::{Project, provenance, values};
use crate::ImportError;
use crate::dialogue::statements::{Statement as Record, Target};
use crate::dialogue::values::Metadata;
use crate::dialogue::{BlockRecord, Origin};
use crate::names::FileIndex;

/// Headers that only place a node in an editor.
const EDITOR_HEADERS: [&str; 2] = ["colorID", "position"];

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
        if header.value.is_empty() || EDITOR_HEADERS.contains(&header.key) {
            continue;
        }
        let schema = lowering.project.types;
        if header.key != "when"
            && !values::add_metadata(&mut metadata, header.key, header.value, schema)
        {
            let detail = format!("The header `{}` is left out.", header.at.text.trim());
            lowering.loss(header.at, detail);
        }
    }
    let statements = lowering.statements(&node.body, &Next::To(None))?;
    let mut block = block_of(id, place, node, statements)?;
    block.metadata = metadata;
    lowering.lowered.blocks.push(block);
    while let Some(Waiting {
        id,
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
            origin: Origin::Added,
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
            original_id: Some(node.title.to_owned()),
        },
    })
}

/// Statements that need a block of their own.
struct Waiting<'n, 's> {
    id: String,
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

    pub(super) fn problem(&mut self, at: SourceLine<'s>, detail: impl Into<Cow<'static, str>>) {
        self.lowered.problems.push(Problem::new(at, detail));
    }

    pub(super) fn loss(&mut self, at: SourceLine<'s>, detail: impl Into<Cow<'static, str>>) {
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
        let mut records = Vec::with_capacity(statements.len());
        for (index, statement) in statements.iter().enumerate() {
            let rest = &statements[index + 1..];
            if statement.completes_in_option() {
                let is_last = rest.iter().all(Statement::is_comment);
                let next = if is_last {
                    next.clone()
                } else {
                    Next::To(Some(self.block(rest, next).into()))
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
                self.unreachable(rest);
                records.extend(comments(rest));
                return Ok(records);
            }
        }
        go(&mut records, next);
        Ok(records)
    }

    /// Gives `statements` a block of their own, and returns its ID.
    pub(super) fn block(&mut self, statements: &'n [Statement<'s>], next: &Next) -> String {
        let id = self.project.blocks.unused(&self.node);
        self.waiting.push_back(Waiting {
            id: id.clone(),
            statements,
            next: next.clone(),
        });
        id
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

fn comments<'s>(statements: &'s [Statement<'_>]) -> impl Iterator<Item = Record<'static>> + 's {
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
