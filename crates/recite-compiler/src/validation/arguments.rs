//! Checks a call's arguments against its schema signature. Conditions and
//! effects share this policy and differ only in the diagnostics they report.
use recite_core::{
    ScalarValue, SourceSpan,
    ast::{Argument, CallArgument},
    schema::{
        ArgumentPlaces, MisplacedArgument, ParameterDefinition, ProjectSchema,
        SchemaTypeDefinition, SchemaTypeRef, first_ambiguous_argument,
    },
};

use super::state::{SchemaEvidence, Validator};
use crate::diagnostics::{self, CallDiagnostics};

/// A call as its arguments are checked.
pub(super) struct Call<'a> {
    pub(super) function: &'a str,
    pub(super) args: &'a [CallArgument],
    /// Where the call is written, for problems that belong to no single argument.
    pub(super) span: &'a SourceSpan,
}

impl Call<'_> {
    fn value_span(&self, index: usize) -> SourceSpan {
        self.args[index]
            .value_span
            .clone()
            .unwrap_or_else(|| self.span.clone())
    }

    fn is_named(&self) -> bool {
        self.args.iter().any(|argument| argument.name.is_some())
    }
}

/// Where an argument's name and value are written.
pub(super) fn argument_spans(argument: &CallArgument) -> impl Iterator<Item = &SourceSpan> {
    argument
        .name
        .iter()
        .map(|name| &name.span)
        .chain(&argument.value_span)
}

impl Validator<'_> {
    pub(super) fn reject_named_arguments_without_schema(&mut self, call: &Call<'_>) {
        if let SchemaEvidence::Absent = self.schema
            && let Some(name) = call.args.iter().find_map(|argument| argument.name.as_ref())
        {
            self.diagnostics
                .push(diagnostics::named_argument_without_schema(
                    call.function,
                    name,
                ));
        }
    }

    pub(super) fn validate_call_arguments(
        &mut self,
        schema: &ProjectSchema,
        call: &Call<'_>,
        params: &[ParameterDefinition],
        messages: &CallDiagnostics,
    ) {
        let before = self.diagnostics.len();
        let places = ArgumentPlaces::new(params, call.args);
        if params.is_empty() || !call.is_named() {
            self.validate_arity(call, params.len(), messages);
        } else {
            self.validate_names(call, params, &places, messages);
        }
        for (index, place) in places.parameters().iter().enumerate() {
            let Ok(parameter) = place else {
                continue;
            };
            let ParameterDefinition { name, type_ref, .. } = &params[*parameter];
            let Err(mismatch) = check_argument(schema, &call.args[index].value, type_ref) else {
                continue;
            };
            let span = call.value_span(index);
            self.diagnostics.push(match mismatch {
                ArgumentMismatch::WrongType(actual) => {
                    messages.wrong_argument_type(call.function, name, type_ref, actual, span)
                }
                ArgumentMismatch::UnknownValue(value) => {
                    let diagnostic =
                        messages.invalid_argument_value(call.function, name, type_ref, value, span);
                    match &call.args[index].value {
                        Argument::Identifier(_) => diagnostics::or_lookalike(
                            diagnostic,
                            value,
                            known_values(schema, type_ref),
                        ),
                        Argument::Value(_) => diagnostic,
                    }
                }
            });
        }
        if self.diagnostics.len() > before {
            return;
        }
        if let Some(index) = first_ambiguous_argument(params, call.args) {
            self.diagnostics.push(diagnostics::same_type_by_position(
                call.function,
                &params[index].type_ref,
                &params[index].name,
                call.value_span(index),
            ));
        }
    }

    fn validate_arity(&mut self, call: &Call<'_>, expected: usize, messages: &CallDiagnostics) {
        let actual = call.args.len();
        if actual == expected {
            return;
        }
        let span = if actual > expected {
            call.value_span(expected)
        } else {
            call.span.clone()
        };
        self.diagnostics
            .push(messages.wrong_arity(call.function, expected, actual, span));
    }

    fn validate_names(
        &mut self,
        call: &Call<'_>,
        params: &[ParameterDefinition],
        places: &ArgumentPlaces,
        messages: &CallDiagnostics,
    ) {
        let before = self.diagnostics.len();
        for (index, (argument, place)) in call.args.iter().zip(places.parameters()).enumerate() {
            let Err(misplaced) = place else {
                continue;
            };
            self.diagnostics.push(match (misplaced, &argument.name) {
                (MisplacedArgument::UnknownName, Some(name)) => diagnostics::or_lookalike(
                    diagnostics::unknown_argument_name(call.function, name, params),
                    &name.text,
                    params.iter().map(|parameter| parameter.name.as_str()),
                ),
                (MisplacedArgument::Repeated, Some(name)) => {
                    diagnostics::repeated_argument(call.function, name)
                }
                _ => messages.wrong_arity(
                    call.function,
                    params.len(),
                    call.args.len(),
                    call.value_span(index),
                ),
            });
        }
        // A misspelled or repeated name usually explains the one that is missing.
        if self.diagnostics.len() > before {
            return;
        }
        for (parameter, argument) in params.iter().zip(places.arguments()) {
            if argument.is_none() {
                self.diagnostics.push(diagnostics::missing_argument(
                    call.function,
                    &parameter.name,
                    call.span.clone(),
                ));
            }
        }
    }
}

/// Why an argument does not satisfy its parameter type.
enum ArgumentMismatch<'a> {
    /// The argument's shape cannot carry the parameter type; holds the
    /// argument's displayed type.
    WrongType(&'static str),
    /// The argument names a value the referenced schema set does not declare.
    UnknownValue(&'a str),
}

fn check_argument<'a>(
    schema: &ProjectSchema,
    argument: &'a Argument,
    type_ref: &SchemaTypeRef,
) -> Result<(), ArgumentMismatch<'a>> {
    let wrong_type = || ArgumentMismatch::WrongType(display_argument_type(argument));
    let known = |known: bool, value: &'a str| {
        if known {
            Ok(())
        } else {
            Err(ArgumentMismatch::UnknownValue(value))
        }
    };
    let valid_shape = match type_ref {
        SchemaTypeRef::String => matches!(argument, Argument::Value(ScalarValue::String(_))),
        SchemaTypeRef::Symbol => matches!(argument, Argument::Identifier(_)),
        SchemaTypeRef::Int => matches!(argument, Argument::Value(ScalarValue::Integer(_))),
        SchemaTypeRef::Float => matches!(argument, Argument::Value(ScalarValue::Float(_))),
        SchemaTypeRef::Bool => matches!(argument, Argument::Value(ScalarValue::Boolean(_))),
        SchemaTypeRef::Speaker => {
            let value = argument_reference_value(argument).ok_or_else(wrong_type)?;
            return known(schema.speakers.contains_key(value), value);
        }
        SchemaTypeRef::Enum(enum_name) => {
            let value = argument_reference_value(argument).ok_or_else(wrong_type)?;
            let SchemaTypeDefinition::Enum(definition) =
                schema.types.get(enum_name).ok_or_else(wrong_type)?;
            return known(definition.values.contains(value), value);
        }
        SchemaTypeRef::Registry(registry_name) => {
            let value = argument_reference_value(argument).ok_or_else(wrong_type)?;
            let registry = schema
                .registries
                .get(registry_name)
                .ok_or_else(wrong_type)?;
            return known(registry.values.contains(value), value);
        }
        SchemaTypeRef::Array(_) => false,
    };
    if valid_shape {
        Ok(())
    } else {
        Err(wrong_type())
    }
}

/// The values a schema type lists, when it lists any.
pub(super) fn known_values<'s>(
    schema: &'s ProjectSchema,
    type_ref: &SchemaTypeRef,
) -> Vec<&'s str> {
    let values = match type_ref {
        SchemaTypeRef::Speaker => return schema.speakers.keys().map(String::as_str).collect(),
        SchemaTypeRef::Enum(name) => schema.types.get(name).map(|definition| {
            let SchemaTypeDefinition::Enum(definition) = definition;
            &definition.values
        }),
        SchemaTypeRef::Registry(name) => schema.registries.get(name).map(|found| &found.values),
        _ => None,
    };
    values.into_iter().flatten().map(String::as_str).collect()
}

fn argument_reference_value(argument: &Argument) -> Option<&str> {
    match argument {
        Argument::Identifier(value) => Some(value.as_str()),
        Argument::Value(ScalarValue::String(value)) => Some(value.as_str()),
        Argument::Value(_) => None,
    }
}

fn display_argument_type(argument: &Argument) -> &'static str {
    match argument {
        Argument::Identifier(_) => "identifier",
        Argument::Value(ScalarValue::String(_)) => "string",
        Argument::Value(ScalarValue::Integer(_)) => "int",
        Argument::Value(ScalarValue::Float(_)) => "float",
        Argument::Value(ScalarValue::Boolean(_)) => "bool",
    }
}
