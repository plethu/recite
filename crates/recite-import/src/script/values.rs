//! A script's values as Recite's.
use std::borrow::Cow;

use recite_core::lexical::{is_name, is_symbol};
use recite_core::schema::{ParameterDefinition, ProjectSchema, SchemaTypeRef};

use super::Project;
use super::expression::{self, Assignment, Expression, Literal};
use super::state::Stated;
use super::syntax::{Args, Effect, Word};
use crate::dialogue::values::{
    Arg, Call, Condition, Metadata, MetadataEntry, MetadataValue, Scalar,
};
use crate::guidance::Advice;

pub(super) fn line_condition(
    condition: &Result<Expression<'_>, Advice>,
    tool: &super::Tool,
) -> Advice {
    let mut advice = Advice::from(
        "In Recite, put the condition before the line with `:if` and indent the line under it.",
    );
    match condition {
        Err(problem) => advice.remedy = problem.remedy,
        Ok(expression) => expression.visit(&mut |part| {
            if let Expression::Call(call) | Expression::Equals(call, _) = part
                && let Some(remedy) = tool.function_remedy
                && advice.remedy.is_none()
            {
                advice.remedy = remedy(call.function);
            }
        }),
    }
    advice
}

pub(super) fn condition(
    expression: &Expression<'_>,
    project: &mut Project<'_>,
) -> Result<Condition<'static>, Advice> {
    match expression {
        Expression::Call(call) => Ok(Condition::Call(self::call(call, project)?)),
        Expression::Not(expression) => Ok(Condition::Not(condition(expression, project)?.into())),
        Expression::All(expressions) => conditions(expressions, project).map(Condition::All),
        Expression::Any(expressions) => conditions(expressions, project).map(Condition::Any),
        Expression::Equals(call, _) => Err(function_advice(
            project,
            call.function,
            format!(
                "Recite can't compare what `{}` returns here. Use a function that returns `true` or \
             `false`.",
                call.function
            ),
        )),
        Expression::Variable(question) => {
            let Stated { function, value } = project.state.question(question)?;
            Ok(Condition::Call(asked(
                &function,
                value.as_slice(),
                project.types,
            )?))
        }
    }
}

fn conditions(
    expressions: &[Expression<'_>],
    project: &mut Project<'_>,
) -> Result<Vec<Condition<'static>>, Advice> {
    expressions
        .iter()
        .map(|expression| condition(expression, project))
        .collect()
}

pub(super) fn call(
    call: &expression::Call<'_>,
    project: &Project<'_>,
) -> Result<Call<'static>, Advice> {
    if project.tool.functions.contains(&call.function) {
        return Err(function_advice(
            project,
            call.function,
            format!(
                "Recite has no `{}`. Use a function in your game instead.",
                call.function
            ),
        ));
    }
    Ok(asked(call.function, &call.args, project.types)?)
}

fn function_advice(project: &Project<'_>, function: &str, detail: String) -> Advice {
    Advice {
        detail: detail.into(),
        remedy: project
            .tool
            .function_remedy
            .and_then(|remedy| remedy(function)),
    }
}

fn asked(
    function: &str,
    args: &[Literal<'_>],
    schema: Option<&ProjectSchema>,
) -> Result<Call<'static>, String> {
    let params = schema
        .and_then(|schema| schema.conditions.get(function))
        .map(|definition| definition.params.as_slice());
    named(function, literals(args, params))
}

/// The effect that does what an assignment does.
pub(super) fn assignment(
    variable: &str,
    assignment: &Assignment<'_>,
    project: &mut Project<'_>,
) -> Result<Call<'static>, String> {
    let Stated { function, value } = project.state.assignment(variable, assignment)?;
    let params = effect_params(project.types, &function);
    named(&function, literals(value.as_slice(), params))
}

fn effect_params<'a>(
    schema: Option<&'a ProjectSchema>,
    function: &str,
) -> Option<&'a [ParameterDefinition]> {
    let definition = schema?.effects.get(function)?;
    Some(&definition.params)
}

fn literals(args: &[Literal<'_>], params: Option<&[ParameterDefinition]>) -> Vec<Arg<'static>> {
    args.iter()
        .enumerate()
        .map(|(index, arg)| {
            let type_ref = parameter_type(params, index);
            Arg {
                parameter: None,
                value: match arg {
                    Literal::Text(text) => string(text, type_ref),
                    Literal::Number(number) => {
                        self::number(number, type_ref).unwrap_or_else(|| string(number, type_ref))
                    }
                    Literal::Boolean(value) if type_ref == Some(&SchemaTypeRef::String) => {
                        string(&value.to_string(), type_ref)
                    }
                    Literal::Boolean(value) => Scalar::Boolean(*value),
                },
            }
        })
        .collect()
}

pub(super) fn effect(
    effect: &Effect<'_>,
    schema: Option<&ProjectSchema>,
) -> Result<Call<'static>, Advice> {
    let params = effect_params(schema, &effect.function);
    let args = match effect.args.as_ref().map_err(Advice::clone)? {
        Args::Values(values) => literals(values, params),
        Args::Words(words) => arguments(words, params),
    };
    named(&effect.function, args).map_err(Advice::from)
}

fn arguments(words: &[Word], params: Option<&[ParameterDefinition]>) -> Vec<Arg<'static>> {
    words
        .iter()
        .enumerate()
        .map(|(index, word)| {
            let type_ref = parameter_type(params, index);
            Arg {
                parameter: None,
                value: if word.is_quoted {
                    string(&word.text, type_ref)
                } else {
                    scalar(&word.text, type_ref).unwrap_or_else(|| string(&word.text, type_ref))
                },
            }
        })
        .collect()
}

fn named(function: &str, args: Vec<Arg<'static>>) -> Result<Call<'static>, String> {
    if !is_name(function) {
        return Err(format!(
            "Recite can't have a function called `{function}`. Rename it."
        ));
    }
    Ok(Call {
        function: function.to_owned().into(),
        args,
    })
}

fn parameter_type(params: Option<&[ParameterDefinition]>, index: usize) -> Option<&SchemaTypeRef> {
    params?.get(index).map(|param| &param.type_ref)
}

/// Text, as a bare word where the schema has a list to choose from.
fn string(text: &str, type_ref: Option<&SchemaTypeRef>) -> Scalar<'static> {
    let is_choice = matches!(
        type_ref,
        Some(
            SchemaTypeRef::Symbol
                | SchemaTypeRef::Speaker
                | SchemaTypeRef::Enum(_)
                | SchemaTypeRef::Registry(_)
        )
    );
    let text = Cow::Owned(text.to_owned());
    if is_choice && is_symbol(&text) {
        Scalar::Identifier { identifier: text }
    } else {
        Scalar::String(text)
    }
}

fn number(text: &str, type_ref: Option<&SchemaTypeRef>) -> Option<Scalar<'static>> {
    let is_number = text
        .trim_prefix('-')
        .split('.')
        .all(|digits| !digits.is_empty() && digits.bytes().all(|digit| digit.is_ascii_digit()));
    if !is_number || matches!(type_ref, Some(SchemaTypeRef::String)) {
        return None;
    }
    if matches!(type_ref, Some(SchemaTypeRef::Float)) || text.contains('.') {
        text.parse().ok().map(Scalar::Float)
    } else {
        text.parse().ok().map(Scalar::Integer)
    }
}

/// A number, or true or false, when that's what unquoted `text` is.
fn scalar(text: &str, type_ref: Option<&SchemaTypeRef>) -> Option<Scalar<'static>> {
    match text {
        "true" | "True" if !matches!(type_ref, Some(SchemaTypeRef::String)) => {
            Some(Scalar::Boolean(true))
        }
        "false" | "False" if !matches!(type_ref, Some(SchemaTypeRef::String)) => {
            Some(Scalar::Boolean(false))
        }
        _ => number(text, type_ref),
    }
}

/// Fields of a header or statement that metadata can't use.
const RESERVED: [&str; 8] = [
    "bind", "default", "echo", "id", "plural", "reason", "requires", "speaker",
];

/// Adds a hashtag's or header's `key` and `value` to `metadata`, unless Recite can't have it.
pub(super) fn add_metadata(
    metadata: &mut Metadata<'static>,
    key: &str,
    value: &str,
    schema: Option<&ProjectSchema>,
) -> bool {
    let type_ref = schema
        .and_then(|schema| schema.metadata.get(key))
        .map(|definition| &definition.type_ref);
    if !is_name(key) || RESERVED.contains(&key) || value.is_empty() {
        return false;
    }
    let single = |value: &str, type_ref: Option<&SchemaTypeRef>| {
        scalar(value, type_ref).unwrap_or_else(|| match type_ref {
            None if is_symbol(value) => Scalar::Identifier {
                identifier: value.to_owned().into(),
            },
            _ => string(value, type_ref),
        })
    };
    let value = match type_ref {
        Some(SchemaTypeRef::Array(item)) => MetadataValue::List(
            value
                .split_whitespace()
                .map(|value| single(value, Some(item)))
                .collect(),
        ),
        _ => MetadataValue::Scalar(single(value, type_ref)),
    };
    metadata.push(MetadataEntry {
        key: key.to_owned().into(),
        value,
    });
    true
}
