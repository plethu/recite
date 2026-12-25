//! The schema for a script that came without one.
use recite_core::schema::ProjectSchema;

use super::expression::{self, Expression};
use super::lower::Place;
use super::syntax::{Said, Script, SourceLine, StatementKind};
use super::{Dialogue, provenance, reader, values, variables, whole};
use crate::diagnostics::{ImportIssue, item};
use crate::infer::{self, Conflict};
use crate::names::FileIndex;
use crate::{ImportError, ImportItem, ImportRequest};

/// How much of a project's schema there is to read its dialogue by.
#[derive(Clone, Copy)]
pub(super) enum Known<'a> {
    Given(&'a ProjectSchema),
    /// The dialogue's own, which says what type each value has and nothing else new.
    Inferred(&'a ProjectSchema),
    Nothing,
}

impl<'a> Known<'a> {
    pub(super) const fn given(self) -> Option<&'a ProjectSchema> {
        match self {
            Self::Given(schema) => Some(schema),
            Self::Inferred(_) | Self::Nothing => None,
        }
    }

    pub(super) const fn any(self) -> Option<&'a ProjectSchema> {
        match self {
            Self::Given(schema) | Self::Inferred(schema) => Some(schema),
            Self::Nothing => None,
        }
    }
}

pub(super) fn infer(dialogue: &Dialogue<'_>) -> Result<ProjectSchema, Conflict> {
    let known = infer::Known {
        display_names: &dialogue.project.speakers.display_names(),
        amounts: &dialogue.project.state.amounts(),
    };
    infer::schema(&dialogue.files, &known)
}

/// Reports that a project has no schema because of `conflict`.
pub(super) fn conflict(
    request: &ImportRequest<'_>,
    conflict: &Conflict,
) -> Result<ImportItem, ImportError> {
    let mut uses = Uses {
        name: &conflict.name,
        found: Vec::new(),
    };
    for (index, file) in request.files.iter().enumerate() {
        let place = Place {
            file: FileIndex::new(index),
            source_id: file.source_id,
        };
        uses.find(place, &reader::parse(file.source));
    }
    let provenance = match uses.odd_one_out() {
        Some(used) => provenance(used.place.source_id, &[used.at])?,
        None => whole(request, "schema"),
    };
    let detail = format!(
        "The project has no schema. {} Use it the same way everywhere to get one.",
        conflict.reason
    );
    item(ImportIssue::Loss, provenance, "schema", detail)
}

#[derive(Eq, PartialEq)]
enum Shape {
    Command { args: Option<usize> },
    Condition { args: usize, is_compared: bool },
    Tag { is_closed: bool },
}

struct Use<'a> {
    place: Place<'a>,
    at: SourceLine<'a>,
    shape: Shape,
}

/// Where a script uses something.
struct Uses<'a> {
    name: &'a str,
    found: Vec<Use<'a>>,
}

impl<'a> Uses<'a> {
    fn find(&mut self, place: Place<'a>, script: &Script<'a>) {
        variables::visit(std::slice::from_ref(script), &mut |statement| {
            let at = statement.at;
            match &statement.kind {
                StatementKind::Command(command)
                    if command.split_whitespace().next() == Some(self.name) =>
                {
                    let args = values::command(command, None).ok();
                    let args = args.map(|call| call.args.len());
                    self.add(place, at, Shape::Command { args });
                }
                StatementKind::If(branches) => {
                    for branch in branches {
                        self.condition(place, branch.at, branch.condition);
                    }
                }
                StatementKind::Options(choices) => {
                    for choice in choices {
                        self.condition(place, choice.at, choice.said.condition);
                        self.tag(place, choice.at, &choice.said);
                    }
                }
                StatementKind::Line(said) => self.tag(place, at, said),
                _ => {}
            }
        });
    }

    fn add(&mut self, place: Place<'a>, at: SourceLine<'a>, shape: Shape) {
        self.found.push(Use { place, at, shape });
    }

    fn condition(&mut self, place: Place<'a>, at: SourceLine<'a>, source: Option<&str>) {
        let Some(Ok(condition)) = source.map(expression::parse) else {
            return;
        };
        condition.visit(&mut |part| {
            let (call, is_compared) = match part {
                Expression::Call(call) => (call, false),
                Expression::Equals(call, _) => (call, true),
                _ => return,
            };
            if call.function == self.name {
                let args = call.args.len();
                self.add(place, at, Shape::Condition { args, is_compared });
            }
        });
    }

    fn tag(&mut self, place: Place<'a>, at: SourceLine<'a>, said: &Said<'_>) {
        if said.text.contains(&format!("[{}", self.name)) {
            let is_closed = said.text.contains(&format!("[/{}]", self.name));
            self.add(place, at, Shape::Tag { is_closed });
        }
    }

    /// The first use that isn't like the ones before it.
    fn odd_one_out(&self) -> Option<&Use<'a>> {
        let first = self.found.first()?;
        let differs = |used: &&Use<'_>| used.shape != first.shape;
        Some(self.found.iter().find(differs).unwrap_or(first))
    }
}
