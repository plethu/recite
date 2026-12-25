//! Yarn nodes as Recite blocks.
//!
//! A Recite choice only jumps, so what an option says before the dialogue carries on becomes a
//! block of its own, and so does whatever comes after a group of options like that.
use std::borrow::Cow;
use std::collections::VecDeque;

use recite_core::ast::EffectMode;
use recite_core::schema::ProjectSchema;

use super::syntax::{Node, SourceLine, Statement, StatementKind};
use super::{Problem, Project, provenance, values, variables};
use crate::ImportError;
use crate::dialogue::statements::{Statement as Record, Target};
use crate::dialogue::values::{Call, Metadata};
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
    /// What stops the node from being imported.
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
    node: &'n Node<'s>,
) -> Result<Lowered<'s>, ImportError> {
    let id = project.blocks.local(place.file, node.title);
    let mut lowering = Lowering {
        project,
        place,
        node: id.clone(),
        waiting: VecDeque::new(),
        lowered: Lowered::default(),
    };
    let mut metadata = Metadata::new();
    for header in &node.headers {
        if header.value.is_empty() || EDITOR_HEADERS.contains(&header.key) {
            continue;
        }
        let schema = lowering.project.types;
        if header.key == "when" {
            lowering.problem(header.at, "Recite can't choose between nodes with `when:`.");
        } else if !values::add_metadata(&mut metadata, header.key, header.value, schema) {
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

/// A block for a node that isn't imported, so that what leads to it still can.
pub(super) fn empty(
    id: String,
    place: Place<'_>,
    node: &Node<'_>,
) -> Result<BlockRecord<'static>, ImportError> {
    let statements = vec![
        comment("Not imported from Yarn Spinner. Write this block by hand."),
        Record::Jump { target: None },
    ];
    block_of(id, place, node, statements)
}

fn block_of(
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
            provenance: provenance(place.source_id, node.at)?,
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
    waiting: VecDeque<Waiting<'n, 's>>,
    lowered: Lowered<'s>,
}

impl<'n, 's> Lowering<'n, '_, 's> {
    pub(super) fn unreachable(&mut self, at: SourceLine<'s>) {
        self.loss(at, "Nothing leads here, so it's left out.");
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
                self.statement(statement, &next, &mut records)?;
                if is_last {
                    records.extend(comments(rest));
                }
                if let StatementKind::If(branches) = &statement.kind
                    && branches.iter().all(|branch| branch.condition.is_some())
                {
                    go(&mut records, &next);
                }
                return Ok(records);
            }
            self.statement(statement, &Next::Following, &mut records)?;
            if !statement.completes() {
                if let Some(unreachable) = rest.iter().find(|statement| !statement.is_comment()) {
                    self.unreachable(unreachable.at);
                }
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

    fn statement(
        &mut self,
        statement: &'n Statement<'s>,
        next: &Next,
        records: &mut Vec<Record<'static>>,
    ) -> Result<(), ImportError> {
        let at = statement.at;
        match &statement.kind {
            StatementKind::Line(said) => {
                if said.condition.is_some() {
                    self.problem(
                        at,
                        "In Recite, only an option can have a condition after it.",
                    );
                }
                records.extend(self.line(at, said)?.map(Record::Line));
            }
            StatementKind::Options(choices) => {
                if choices.iter().all(|choice| choice.said.condition.is_some()) {
                    self.loss(
                        at,
                        "If no option here is available, Yarn Spinner carries on. Recite waits for \
                         a choice, so add one without a condition.",
                    );
                }
                let mut notes = Vec::new();
                let mut group = Vec::with_capacity(choices.len());
                for choice in choices {
                    group.extend(self.choice(choice, next, &mut notes)?.map(Record::Choice));
                }
                add_choices(records, group, notes);
            }
            StatementKind::If(branches) => {
                let branches = self.conditions(branches);
                records.extend(self.branches(&branches, next)?);
            }
            StatementKind::Jump(target) => {
                let target = self.target(at, target);
                records.push(Record::Jump { target });
            }
            StatementKind::Stop => records.push(Record::Jump { target: None }),
            StatementKind::Declare(declaration) => match variables::starting_value(declaration) {
                Err(detail) => self.loss(at, detail),
                Ok(Some(detail)) if !self.project.writes_game_code => self.loss(at, detail),
                Ok(_) => {}
            },
            StatementKind::Set(source) => {
                let call = values::assignment(source, self.project);
                self.effect(at, call, records);
            }
            StatementKind::Command(command) => {
                let call = values::command(command, self.project.types);
                self.effect(at, call, records);
            }
            StatementKind::Comment(text) => records.push(comment(text)),
        }
        Ok(())
    }

    fn effect(
        &mut self,
        at: SourceLine<'s>,
        call: Result<Call<'static>, String>,
        records: &mut Vec<Record<'static>>,
    ) {
        match call {
            Ok(call) => records.push(Record::Effect {
                mode: effect_mode(self.project.schema, &call.function)
                    .to_string()
                    .into(),
                call,
            }),
            Err(detail) => self.problem(at, detail),
        }
    }

    pub(super) fn target(&mut self, at: SourceLine<'s>, title: &str) -> Target<'static> {
        match self.project.blocks.resolve(self.place.file, title) {
            Ok(Some(block)) => return Some(block.into()),
            Ok(None) => self.problem(at, format!("No node is called `{title}`.")),
            Err(ambiguous) => self.problem(at, ambiguous.detail(title)),
        }
        None
    }
}

/// Puts a group of options in the line just before it. A line's choices can't have comments
/// between them, so comments go before the line.
fn add_choices(
    records: &mut Vec<Record<'static>>,
    mut group: Vec<Record<'static>>,
    notes: Vec<&str>,
) {
    let line = records
        .iter()
        .rposition(|record| !matches!(record, Record::Comment { .. }))
        .filter(|index| matches!(&records[*index], Record::Line(line) if line.choices.is_empty()));
    let line = line.map(|index| records.remove(index));
    records.extend(notes.into_iter().map(comment));
    match line {
        Some(Record::Line(mut line)) => {
            line.choices = group;
            records.push(Record::Line(line));
        }
        _ => records.append(&mut group),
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

fn comment(text: &str) -> Record<'static> {
    Record::Comment {
        text: text.to_owned().into(),
    }
}

/// Yarn Spinner waits for a command to finish, so a condition after it sees what it changed. Only a
/// blocking effect does the same, unless the schema doesn't allow one.
fn effect_mode(schema: Option<&ProjectSchema>, function: &str) -> EffectMode {
    let Some(definition) = schema.and_then(|schema| schema.effects.get(function)) else {
        return EffectMode::Blocking;
    };
    [
        EffectMode::Blocking,
        EffectMode::Immediate,
        EffectMode::Deferred,
    ]
    .into_iter()
    .find(|mode| definition.modes.contains(mode))
    .unwrap_or(EffectMode::Blocking)
}
