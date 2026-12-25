//! Metadata, calls and conditions as JSON.
use recite_core::ScalarValue;
use recite_core::ast::{
    Argument, CallArgument, ConditionCall, ConditionExpression, SourceMetadata,
    SourceMetadataScalar, SourceMetadataValue,
};
use recite_core::schema::{ArgumentPlaces, ParameterDefinition, ProjectSchema};

use crate::dialogue::values::{
    Arg, Call, Condition, Metadata, MetadataEntry, MetadataValue, Scalar,
};
use crate::export::walk::condition_parameters;

pub(super) fn metadata(metadata: &SourceMetadata) -> Metadata<'_> {
    metadata
        .iter()
        .map(|entry| MetadataEntry {
            key: entry.key.as_str().into(),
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
        SourceMetadataScalar::Symbol(name) => Scalar::Identifier {
            identifier: name.into(),
        },
        SourceMetadataScalar::StringLiteral(text) => Scalar::String(text.into()),
        SourceMetadataScalar::Integer(number) => Scalar::Integer(*number),
        SourceMetadataScalar::Float(number) => Scalar::Float(*number),
        SourceMetadataScalar::Bool(value) => Scalar::Boolean(*value),
    }
}

fn argument(argument: &Argument) -> Scalar<'_> {
    match argument {
        Argument::Identifier(name) => Scalar::Identifier {
            identifier: name.into(),
        },
        Argument::Value(ScalarValue::String(text)) => Scalar::String(text.into()),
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
                    parameter: Some(param.name.as_str().into()),
                    value: argument(&args[(*index)?].value),
                })
            })
            .collect(),
        None => args
            .iter()
            .map(|arg| Arg {
                parameter: arg.name.as_ref().map(|name| name.text.as_str().into()),
                value: argument(&arg.value),
            })
            .collect(),
    };
    Call {
        function: function.into(),
        args,
    }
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
