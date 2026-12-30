//! A script's statements as Recite's.
use crate::{MigrationRemedy, guidance::Advice};
use recite_core::ast::EffectMode;
use recite_core::schema::ProjectSchema;

use super::lower::{Lowering, Next, comment};
use super::syntax::{Options, SourceLine, Statement, StatementKind};
use super::{values, variables};
use crate::ImportError;
use crate::dialogue::statements::Statement as Record;
use crate::dialogue::values::Call;

impl<'n, 's> Lowering<'n, '_, 's> {
    /// Whether `statement` could be converted. Otherwise, it's left as a `TODO`.
    pub(super) fn statement(
        &mut self,
        statement: &'n Statement<'s>,
        next: &Next,
        records: &mut Vec<Record<'static>>,
    ) -> Result<bool, ImportError> {
        let at = statement.at;
        let converted = match &statement.kind {
            StatementKind::Line(said) => self.attempt(|lowering| {
                if said.condition.is_some() {
                    lowering.problem(
                        at,
                        "In Recite, only an option can have a condition after it. Put this line \
                         inside an `<<if>>`.",
                    );
                }
                Ok(lowering.line(at, said)?.map(Record::Line))
            })?,
            StatementKind::Options(options) => {
                return self.options(at, options, next, records);
            }
            StatementKind::If(branches) => match self.conditions(branches) {
                Some(branches) => {
                    records.extend(self.branches(branches, next)?);
                    return Ok(true);
                }
                None => {
                    for branch in branches {
                        self.keep_labels(&branch.body, next)?;
                    }
                    None
                }
            },
            StatementKind::Jump(target) => self.attempt(|lowering| {
                let target = lowering.target(at, target);
                Ok(Some(Record::Jump { target }))
            })?,
            // What follows a label is a block of its own.
            StatementKind::Label(_) => return Ok(true),
            StatementKind::Stop => Some(Record::Jump { target: None }),
            StatementKind::Declare(declaration) => {
                match declaration {
                    Err(detail) => self.loss(at, detail.clone()),
                    Ok((variable, value)) if !self.project.writes_game_code => {
                        let tool = self.project.tool;
                        if let Some(detail) = variables::starting_value(tool, variable, value) {
                            self.loss(at, detail);
                        }
                    }
                    Ok(_) => {}
                }
                return Ok(true);
            }
            StatementKind::Set(change) => match change {
                Ok((variable, assignment)) => {
                    let call = values::assignment(variable, assignment, self.project);
                    self.effect(at, call)
                }
                Err(detail) => {
                    self.problem(
                        at,
                        Advice::with(detail.clone(), MigrationRemedy::Calculation),
                    );
                    None
                }
            },
            StatementKind::Effect(effect) => {
                let call = values::effect(effect, self.project.types);
                self.effect(at, call)
            }
            StatementKind::Comment(text) => Some(comment(text)),
            StatementKind::Unsupported { detail, .. } => {
                self.problem(at, detail.clone());
                None
            }
        };
        let is_converted = converted.is_some();
        match converted {
            Some(record) => records.push(record),
            None => records.push(self.todo(statement.from, statement.last)?),
        }
        Ok(is_converted)
    }

    /// Whether any of `options` could be converted.
    fn options(
        &mut self,
        at: SourceLine<'s>,
        options: &'n Options<'s>,
        next: &Next,
        records: &mut Vec<Record<'static>>,
    ) -> Result<bool, ImportError> {
        let mut notes = Vec::new();
        let mut group = Vec::with_capacity(options.choices.len());
        for choice in &options.choices {
            group.extend(self.choice(choice, next, &mut notes)?);
        }
        if !group.is_empty() && group.iter().all(|choice| choice.requires.is_some()) {
            let target = match next {
                Next::To(Some(target)) => format!(" that jumps to `{target}`"),
                _ => String::new(),
            };
            let detail = format!(
                "If no option here is available, {} {}. Recite waits for a choice, so add one \
                 without a condition{target}.",
                self.project.tool.name,
                if options.can_be_passed {
                    "carries on"
                } else {
                    "stops"
                }
            );
            self.loss(at, detail);
        }
        let is_converted = !group.is_empty();
        let group = group.into_iter().map(Record::Choice).collect();
        add_choices(records, group, notes);
        Ok(is_converted)
    }

    fn effect(
        &mut self,
        at: SourceLine<'s>,
        call: Result<Call<'static>, String>,
    ) -> Option<Record<'static>> {
        match call {
            Ok(call) => Some(Record::Effect {
                mode: effect_mode(self.project.schema, &call.function)
                    .to_string()
                    .into(),
                call,
            }),
            Err(detail) => {
                self.problem(at, detail);
                None
            }
        }
    }
}

/// Puts a group of options in the line just before it. A line's choices can't have comments
/// between them, so comments go before the line.
fn add_choices(
    records: &mut Vec<Record<'static>>,
    mut group: Vec<Record<'static>>,
    notes: Vec<Record<'static>>,
) {
    let line = records
        .iter()
        .rposition(|record| !matches!(record, Record::Comment { .. }))
        .filter(|index| matches!(&records[*index], Record::Line(line) if line.choices.is_empty()));
    let line = line.map(|index| records.remove(index));
    records.extend(notes);
    match line {
        Some(Record::Line(mut line)) => {
            line.choices = group;
            records.push(Record::Line(line));
        }
        _ => records.append(&mut group),
    }
}

/// A script waits for what it asks the game to do, so a condition after that sees what it changed.
/// Only a blocking effect does the same, unless the schema doesn't allow one.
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
