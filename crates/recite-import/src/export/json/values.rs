//! Metadata, calls and conditions as JSON.
use recite_core::ScalarValue;
use recite_core::ast::{
    Argument, CallArgument, ConditionCall, ConditionExpression, SourceMetadata,
    SourceMetadataScalar, SourceMetadataValue,
};
use recite_core::schema::{ArgumentPlaces, ParameterDefinition, ProjectSchema};
use serde::Serialize;

use crate::export::walk::condition_parameters;

pub(super) type Metadata<'a> = Vec<MetadataEntry<'a>>;

/// A list, because a key can repeat.
#[derive(Serialize)]
pub(super) struct MetadataEntry<'a> {
    key: &'a str,
    value: MetadataValue<'a>,
}

#[derive(Serialize)]
#[serde(untagged)]
enum MetadataValue<'a> {
    Scalar(Scalar<'a>),
    List(Vec<Scalar<'a>>),
}

#[derive(Serialize)]
#[serde(untagged)]
enum Scalar<'a> {
    /// A bare word, such as a registry's value, rather than a string.
    Identifier {
        identifier: &'a str,
    },
    String(&'a str),
    Integer(i64),
    Float(f64),
    Boolean(bool),
}

#[derive(Serialize)]
pub(super) struct Call<'a> {
    pub(super) function: &'a str,
    /// In schema order.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    args: Vec<Arg<'a>>,
}

#[derive(Serialize)]
struct Arg<'a> {
    /// The parameter's, when there's a schema to name it.
    #[serde(skip_serializing_if = "Option::is_none")]
    parameter: Option<&'a str>,
    value: Scalar<'a>,
}

#[derive(Serialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum Condition<'a> {
    Call(Call<'a>),
    All(Vec<Condition<'a>>),
    Any(Vec<Condition<'a>>),
    Not(Box<Condition<'a>>),
}

pub(super) fn metadata(metadata: &SourceMetadata) -> Metadata<'_> {
    metadata
        .iter()
        .map(|entry| MetadataEntry {
            key: &entry.key,
            value: match &entry.value {
                SourceMetadataValue::Scalar(value) => MetadataValue::Scalar(scalar(value)),
                SourceMetadataValue::Array(values) => {
                    MetadataValue::List(values.iter().map(scalar).collect())
                }
            },
        })
        .collect()
}

fn scalar(value: &SourceMetadataScalar) -> Scalar<'_> {
    match value {
        SourceMetadataScalar::Symbol(name) => Scalar::Identifier { identifier: name },
        SourceMetadataScalar::StringLiteral(text) => Scalar::String(text),
        SourceMetadataScalar::Integer(number) => Scalar::Integer(*number),
        SourceMetadataScalar::Float(number) => Scalar::Float(*number),
        SourceMetadataScalar::Bool(value) => Scalar::Boolean(*value),
    }
}

fn argument(argument: &Argument) -> Scalar<'_> {
    match argument {
        Argument::Identifier(name) => Scalar::Identifier { identifier: name },
        Argument::Value(ScalarValue::String(text)) => Scalar::String(text),
        Argument::Value(ScalarValue::Integer(number)) => Scalar::Integer(*number),
        Argument::Value(ScalarValue::Float(number)) => Scalar::Float(*number),
        Argument::Value(ScalarValue::Boolean(value)) => Scalar::Boolean(*value),
    }
}

pub(super) fn call<'a>(
    function: &'a str,
    args: &'a [CallArgument],
    params: Option<&'a [ParameterDefinition]>,
) -> Call<'a> {
    let places = params.map(|params| (params, ArgumentPlaces::new(params, args)));
    let args = match &places {
        Some((params, places)) => params
            .iter()
            .zip(places.arguments())
            .filter_map(|(param, index)| {
                Some(Arg {
                    parameter: Some(param.name.as_str()),
                    value: argument(&args[(*index)?].value),
                })
            })
            .collect(),
        None => args
            .iter()
            .map(|arg| Arg {
                parameter: arg.name.as_ref().map(|name| name.text.as_str()),
                value: argument(&arg.value),
            })
            .collect(),
    };
    Call { function, args }
}

pub(super) fn condition_call<'a>(
    schema: Option<&'a ProjectSchema>,
    condition: &'a ConditionCall,
) -> Call<'a> {
    let params = condition_parameters(schema, &condition.function);
    call(&condition.function, &condition.args, params)
}

pub(super) fn condition<'a>(
    schema: Option<&'a ProjectSchema>,
    expression: &'a ConditionExpression,
) -> Condition<'a> {
    let each = |expressions: &'a [ConditionExpression]| {
        expressions
            .iter()
            .map(|expression| condition(schema, expression))
            .collect()
    };
    match expression {
        ConditionExpression::Call(call) => Condition::Call(condition_call(schema, call)),
        ConditionExpression::And(group) => Condition::All(each(&group.expressions)),
        ConditionExpression::Or(group) => Condition::Any(each(&group.expressions)),
        ConditionExpression::Not(unary) => {
            Condition::Not(Box::new(condition(schema, &unary.expression)))
        }
        ConditionExpression::Grouped(unary) => condition(schema, &unary.expression),
    }
}
