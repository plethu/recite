//! Conditions written back out as source.

use recite_core::compiled::{CompiledArgument, CompiledConditionExpression};
use recite_core::{ScalarValue, Value};

use super::super::recording::metadata_text;

/// A condition as written in source: calls joined by `and`, `or` and `not`.
pub(in crate::authoring) fn expression_text(expression: &CompiledConditionExpression) -> String {
    match expression {
        CompiledConditionExpression::Call(call) => call_text(&call.function, &call.args),
        CompiledConditionExpression::And(operands) => join(operands, " and ", operand),
        CompiledConditionExpression::Or(operands) => join(operands, " or ", operand),
        CompiledConditionExpression::Not(negated) => format!("not {}", operand(negated)),
    }
}

/// The opposite of `expression`, without doubling a `not`.
pub(in crate::authoring) fn negated_text(expression: &CompiledConditionExpression) -> String {
    match expression {
        CompiledConditionExpression::Not(negated) => expression_text(negated),
        _ => format!("not {}", operand(expression)),
    }
}

fn operand(expression: &CompiledConditionExpression) -> String {
    match expression {
        CompiledConditionExpression::And(_) | CompiledConditionExpression::Or(_) => {
            format!("({})", expression_text(expression))
        }
        _ => expression_text(expression),
    }
}

fn join(
    operands: &[CompiledConditionExpression],
    separator: &str,
    each: fn(&CompiledConditionExpression) -> String,
) -> String {
    operands
        .iter()
        .map(each)
        .collect::<Vec<_>>()
        .join(separator)
}

pub(in crate::authoring) fn call_text(function: &str, args: &[CompiledArgument]) -> String {
    let args = args
        .iter()
        .map(|argument| match argument {
            CompiledArgument::Identifier(name) => name.clone(),
            CompiledArgument::Value(ScalarValue::String(text)) => {
                serde_json::Value::String(text.clone()).to_string()
            }
            CompiledArgument::Value(value) => metadata_text(&Value::Scalar(value.clone())),
        })
        .collect::<Vec<_>>()
        .join(", ");
    format!("{function}({args})")
}
