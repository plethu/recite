//! The schema for a script that came without one.
use crate::guidance::Advice;
use recite_core::schema::ProjectSchema;

use super::expression::Expression;
use super::lower::Place;
use super::syntax::{Args, Script, SourceLine, StatementKind};
use super::text::Tags;
use super::{Dialogue, Tool, provenance, variables, whole};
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
    tool: &Tool,
    conflict: &Conflict,
) -> Result<ImportItem, ImportError> {
    let mut uses = Uses {
        name: &conflict.name,
        found: Vec::new(),
    };
    let scripts = (tool.parse)(request.files, &Tags::default());
    for (index, (file, script)) in request.files.iter().zip(&scripts).enumerate() {
        let place = Place {
            file: FileIndex::new(index),
            source_id: file.source_id,
        };
        uses.find(place, script);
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
                StatementKind::Effect(effect) if effect.function == self.name => {
                    let args = effect.args.as_ref().ok().map(Args::len);
                    self.add(place, at, Shape::Command { args });
                }
                StatementKind::If(branches) => {
                    for branch in branches {
                        self.condition(place, branch.at, branch.condition.as_ref());
                    }
                }
                StatementKind::Options(options) => {
                    for choice in &options.choices {
                        let said = choice.said.as_ref().ok();
                        let condition = said.and_then(|said| said.condition.as_ref());
                        self.condition(place, choice.at, condition);
                        self.tag(place, choice.at);
                    }
                }
                StatementKind::Line(_) => self.tag(place, at),
                _ => {}
            }
        });
    }

    fn add(&mut self, place: Place<'a>, at: SourceLine<'a>, shape: Shape) {
        self.found.push(Use { place, at, shape });
    }

    fn condition(
        &mut self,
        place: Place<'a>,
        at: SourceLine<'a>,
        condition: Option<&Result<Expression<'_>, Advice>>,
    ) {
        let Some(Ok(condition)) = condition else {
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

    fn tag(&mut self, place: Place<'a>, at: SourceLine<'a>) {
        if at.text.contains(&format!("[{}", self.name)) {
            let is_closed = at.text.contains(&format!("[/{}]", self.name));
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
