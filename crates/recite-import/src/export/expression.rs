//! Conditions as expressions with `and`, `or` and `not`.
use recite_core::ast::{ConditionCall, ConditionExpression};

/// Writes a condition, with `call` writing each function call.
pub(super) fn condition(
    condition: &ConditionExpression,
    call: &mut impl FnMut(&ConditionCall) -> String,
) -> String {
    match condition {
        ConditionExpression::Call(function) => call(function),
        ConditionExpression::And(group) => joined(&group.expressions, " and ", call),
        ConditionExpression::Or(group) => joined(&group.expressions, " or ", call),
        ConditionExpression::Not(unary) => {
            format!("not {}", operand(&unary.expression, call))
        }
        ConditionExpression::Grouped(unary) => self::condition(&unary.expression, call),
    }
}

fn joined(
    expressions: &[ConditionExpression],
    operator: &str,
    call: &mut impl FnMut(&ConditionCall) -> String,
) -> String {
    expressions
        .iter()
        .map(|expression| operand(expression, call))
        .collect::<Vec<_>>()
        .join(operator)
}

/// An operand, in brackets when it has operators of its own: Yarn and Ink give `and` and `or` the
/// same precedence.
fn operand(
    expression: &ConditionExpression,
    call: &mut impl FnMut(&ConditionCall) -> String,
) -> String {
    let written = condition(expression, call);
    match ungrouped(expression) {
        ConditionExpression::And(_) | ConditionExpression::Or(_) => format!("({written})"),
        ConditionExpression::Call(_)
        | ConditionExpression::Not(_)
        | ConditionExpression::Grouped(_) => written,
    }
}

fn ungrouped(expression: &ConditionExpression) -> &ConditionExpression {
    match expression {
        ConditionExpression::Grouped(unary) => ungrouped(&unary.expression),
        _ => expression,
    }
}
