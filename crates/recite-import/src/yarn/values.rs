//! Yarn's values as Recite's.
use std::borrow::Cow;

use recite_core::lexical::{is_name, is_symbol};
use recite_core::schema::{ParameterDefinition, ProjectSchema, SchemaTypeRef};

use super::Project;
use super::expression::{self, Expression, Literal, literal};
use super::scan::expression_len;
use super::state::Stated;
use super::units::braced;
use crate::dialogue::values::{
    Arg, Call, Condition, Metadata, MetadataEntry, MetadataValue, Scalar,
};
use crate::export::YARN_FUNCTIONS;

pub(super) fn condition(
    expression: &Expression<'_>,
    project: &mut Project<'_>,
) -> Result<Condition<'static>, String> {
    match expression {
        Expression::Call(call) => Ok(Condition::Call(self::call(call, project.types)?)),
        Expression::Not(expression) => Ok(Condition::Not(condition(expression, project)?.into())),
        Expression::All(expressions) => conditions(expressions, project).map(Condition::All),
        Expression::Any(expressions) => conditions(expressions, project).map(Condition::Any),
        Expression::Equals(call, _) => Err(format!(
            "Recite can only compare what `{}` answers in an `<<if>>` or `<<elseif>>` of its own.",
            call.function
        )),
        Expression::Variable(question) => {
            let Stated { function, value } = project.state.question(question)?;
            asked(&function, value.as_slice(), project.types).map(Condition::Call)
        }
    }
}

fn conditions(
    expressions: &[Expression<'_>],
    project: &mut Project<'_>,
) -> Result<Vec<Condition<'static>>, String> {
    expressions
        .iter()
        .map(|expression| condition(expression, project))
        .collect()
}

pub(super) fn call(
    call: &expression::Call<'_>,
    schema: Option<&ProjectSchema>,
) -> Result<Call<'static>, String> {
    if YARN_FUNCTIONS.contains(&call.function) {
        return Err(format!(
            "`{}` is built into Yarn Spinner. Use a function of your game's.",
            call.function
        ));
    }
    asked(call.function, &call.args, schema)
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

/// The effect that does what a `<<set>>` does.
pub(super) fn assignment(source: &str, project: &mut Project<'_>) -> Result<Call<'static>, String> {
    let Stated { function, value } = project.state.assignment(source)?;
    let params = project
        .types
        .and_then(|schema| schema.effects.get(&function))
        .map(|definition| definition.params.as_slice());
    named(&function, literals(value.as_slice(), params))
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

/// `source` is a command's name and its arguments.
pub(super) fn command(
    source: &str,
    schema: Option<&ProjectSchema>,
) -> Result<Call<'static>, String> {
    let mut words = words(source)?.into_iter();
    let function = words.next().map(|word| word.text).unwrap_or_default();
    let params = schema
        .and_then(|schema| schema.effects.get(&function))
        .map(|definition| definition.params.as_slice());
    let args = words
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
        .collect();
    named(&function, args)
}

fn named(function: &str, args: Vec<Arg<'static>>) -> Result<Call<'static>, String> {
    if !is_name(function) {
        return Err(format!("Recite can't have a function called `{function}`."));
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

struct Word {
    text: String,
    is_quoted: bool,
}

/// Splits a command at its spaces, outside quotes.
fn words(source: &str) -> Result<Vec<Word>, String> {
    let mut words = Vec::new();
    let mut word: Option<Word> = None;
    let mut in_quotes = false;
    let mut rest = source;
    while let Some(character) = rest.chars().next() {
        let mut len = character.len_utf8();
        if character.is_whitespace() && !in_quotes {
            words.extend(word.take());
        } else {
            let word = word.get_or_insert(Word {
                text: String::new(),
                is_quoted: false,
            });
            match character {
                '"' => {
                    in_quotes.toggle();
                    word.is_quoted = true;
                }
                '\\' if in_quotes && rest[1..].starts_with(['"', '\\']) => {
                    word.text.push_str(&rest[1..2]);
                    len = 2;
                }
                '{' => {
                    len = expression_len(rest);
                    let expression = braced(&rest[..len])?;
                    match literal(expression) {
                        Some(Literal::Text(text))
                            if !in_quotes && text.contains(char::is_whitespace) =>
                        {
                            return Err(format!(
                                "Put quotes around `{{{expression}}}`. Without them, it can be \
                                 split into several arguments."
                            ));
                        }
                        Some(Literal::Text(text)) => word.text.push_str(text),
                        Some(Literal::Number(number)) => word.text.push_str(&number),
                        Some(Literal::Boolean(value)) => word.text.push_str(&value.to_string()),
                        None => {
                            return Err(format!(
                                "An effect in Recite can't use `{expression}`. Your game can look \
                                 it up."
                            ));
                        }
                    }
                }
                _ => word.text.push(character),
            }
        }
        rest = &rest[len..];
    }
    words.extend(word);
    Ok(words)
}
