//! A block's statements as JSON.
use recite_core::SpeakerId;
use recite_core::ast::{
    self, Choice, ChoiceEcho, ChoiceInterpolation, DivertTarget, InterpolationBinding, Line,
    LineInterpolation, MatchPattern, PLURAL_COUNT_BINDING,
};
use recite_core::schema::ProjectSchema;
use serde::Serialize;

use super::values::{Call, Condition, Metadata, call, condition, condition_call, metadata};
use crate::export::ExportError;

#[derive(Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub(super) enum Statement<'a> {
    Line(LineRecord<'a>),
    Choice(ChoiceRecord<'a>),
    Jump {
        target: Target<'a>,
    },
    If {
        condition: Condition<'a>,
        then: Vec<Statement<'a>>,
        #[serde(rename = "else", skip_serializing_if = "Vec::is_empty")]
        otherwise: Vec<Statement<'a>>,
    },
    Match {
        #[serde(flatten)]
        call: Call<'a>,
        cases: Vec<Case<'a>>,
    },
    Effect {
        mode: &'static str,
        #[serde(flatten)]
        call: Call<'a>,
    },
    Comment {
        text: &'a str,
    },
}

#[derive(Serialize)]
pub(super) struct LineRecord<'a> {
    id: &'a str,
    /// The line's own speaker, or its block's.
    #[serde(skip_serializing_if = "Option::is_none")]
    speaker: Option<&'a str>,
    text: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    plural: Option<Plural<'a>>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    placeholders: Vec<Placeholder>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    metadata: Metadata<'a>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    choices: Vec<Statement<'a>>,
}

#[derive(Serialize)]
struct Plural<'a> {
    text: &'a str,
    /// The input that has the count.
    input: String,
}

#[derive(Serialize)]
struct Placeholder {
    name: String,
    input: String,
    /// Unknown without a schema.
    #[serde(rename = "type", skip_serializing_if = "Option::is_none")]
    value_type: Option<&'static str>,
}

#[derive(Serialize)]
pub(super) struct ChoiceRecord<'a> {
    id: &'a str,
    text: &'a str,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    placeholders: Vec<Placeholder>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    metadata: Metadata<'a>,
    #[serde(skip_serializing_if = "Option::is_none")]
    requires: Option<Condition<'a>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    reason: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    echo: Option<Echo<'a>>,
    target: Target<'a>,
}

/// A block's ID, or `None` to end the conversation.
type Target<'a> = Option<&'a str>;

#[derive(Serialize)]
#[serde(rename_all = "snake_case")]
enum Echo<'a> {
    SelectedText,
    Line(&'a str),
}

#[derive(Serialize)]
pub(super) struct Case<'a> {
    /// `null` for `:case _`.
    value: Option<&'a str>,
    statements: Vec<Statement<'a>>,
}

#[derive(Clone, Copy)]
pub(super) struct Writer<'a> {
    pub(super) schema: Option<&'a ProjectSchema>,
    /// The block's.
    pub(super) speaker: Option<&'a str>,
}

impl<'a> Writer<'a> {
    pub(super) fn statements(
        self,
        statements: &'a [ast::Statement],
    ) -> Result<Vec<Statement<'a>>, ExportError> {
        statements
            .iter()
            .map(|statement| self.statement(statement))
            .collect()
    }

    fn statement(self, statement: &'a ast::Statement) -> Result<Statement<'a>, ExportError> {
        Ok(match statement {
            ast::Statement::Line(line) => Statement::Line(self.line(line)?),
            ast::Statement::Choice(choice) => Statement::Choice(self.choice(choice)?),
            ast::Statement::Divert(divert) => Statement::Jump {
                target: target(&divert.target),
            },
            ast::Statement::If(branch) => Statement::If {
                condition: condition(self.schema, &branch.condition),
                then: self.statements(&branch.then_statements)?,
                otherwise: self.statements(&branch.else_statements)?,
            },
            ast::Statement::Match(branch) => Statement::Match {
                call: condition_call(self.schema, &branch.scrutinee),
                cases: branch
                    .arms
                    .iter()
                    .map(|arm| {
                        Ok(Case {
                            value: match &arm.pattern {
                                MatchPattern::Variant(value) => Some(value),
                                MatchPattern::Wildcard => None,
                            },
                            statements: self.statements(&arm.statements)?,
                        })
                    })
                    .collect::<Result<_, ExportError>>()?,
            },
            ast::Statement::Effect(effect) => {
                let definition = self
                    .schema
                    .and_then(|schema| schema.effects.get(&effect.function));
                let params = definition.map(|definition| definition.params.as_slice());
                Statement::Effect {
                    mode: effect.mode.as_str(),
                    call: call(&effect.function, &effect.args, params),
                }
            }
            ast::Statement::Comment(comment) => Statement::Comment {
                text: comment.text.trim(),
            },
        })
    }

    fn line(self, line: &'a Line) -> Result<LineRecord<'a>, ExportError> {
        let id = line
            .id
            .as_ref()
            .ok_or_else(|| ExportError::MissingId(line.span.clone()))?;
        let bindings = line.interpolation_bindings(self.schema);
        let count = match &line.interpolation {
            LineInterpolation::Inputs { plural } => plural.as_ref().map(|plural| &plural.name),
            LineInterpolation::Bound { bindings, .. } => bindings
                .iter()
                .find(|binding| binding.name == PLURAL_COUNT_BINDING)
                .map(|binding| &binding.value),
        };
        let plural = line.plural_source_text.as_ref().map(|text| Plural {
            text: &text.text,
            input: count.cloned().unwrap_or_default(),
        });
        let texts = [Some(&line.source_text), line.plural_source_text.as_ref()];
        let texts = texts.into_iter().flatten().map(|text| text.text.as_str());
        Ok(LineRecord {
            id: id.as_str(),
            speaker: line
                .speaker
                .as_ref()
                .map(SpeakerId::as_str)
                .or(self.speaker),
            text: &line.source_text.text,
            plural,
            placeholders: placeholders(
                bindings,
                self.schema.is_some()
                    || matches!(line.interpolation, LineInterpolation::Bound { .. }),
                &texts.collect::<Vec<_>>(),
            ),
            metadata: metadata(&line.metadata),
            choices: line
                .statements
                .iter()
                .map(|statement| match statement {
                    ast::Statement::Choice(_) => self.statement(statement),
                    _ => Err(ExportError::Invalid),
                })
                .collect::<Result<_, _>>()?,
        })
    }

    fn choice(self, choice: &'a Choice) -> Result<ChoiceRecord<'a>, ExportError> {
        let id = choice
            .id
            .as_ref()
            .ok_or_else(|| ExportError::MissingId(choice.span.clone()))?;
        let jump = choice
            .target
            .as_ref()
            .ok_or_else(|| ExportError::MissingTarget(choice.span.clone()))?;
        let requirement = choice.availability_requirement.as_ref();
        let reason = choice.availability_reason_override.as_ref();
        Ok(ChoiceRecord {
            id: id.as_str(),
            text: &choice.source_text.text,
            placeholders: placeholders(
                choice.interpolation_bindings(self.schema),
                self.schema.is_some()
                    || matches!(choice.interpolation, ChoiceInterpolation::Bound { .. }),
                &[&choice.source_text.text],
            ),
            metadata: metadata(&choice.metadata),
            requires: requirement.map(|required| condition(self.schema, &required.condition)),
            reason: reason.map(|reason| reason.reason_id.as_str()),
            echo: match &choice.echo {
                ChoiceEcho::None => None,
                ChoiceEcho::SelectedText => Some(Echo::SelectedText),
                ChoiceEcho::Line(id) => Some(Echo::Line(id.as_str())),
            },
            target: target(&jump.target),
        })
    }
}

/// The placeholders that `texts` have. A plural line also binds its count, whether or not its text
/// shows it.
fn placeholders(
    bindings: Vec<InterpolationBinding>,
    is_typed: bool,
    texts: &[&str],
) -> Vec<Placeholder> {
    bindings
        .into_iter()
        .filter(|binding| {
            binding.name != PLURAL_COUNT_BINDING
                || texts.iter().any(|text| text.contains("{count}"))
        })
        .map(|binding| Placeholder {
            value_type: is_typed.then(|| binding.value_type.spelling()),
            name: binding.name,
            input: binding.value,
        })
        .collect()
}

fn target(target: &DivertTarget) -> Target<'_> {
    match target {
        DivertTarget::Block(reference) => Some(reference.block_id.as_str()),
        DivertTarget::End => None,
    }
}
