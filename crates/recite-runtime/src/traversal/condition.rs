use recite_core::compiled::views::{CallView, ConditionRef, ConditionView, MatchArmView, Rows};

use crate::DialogueError;
use crate::context::{ConditionExpectedType, ConditionQuery, ConditionValue, DialogueContext};

use super::malformed;

pub(super) fn evaluate_condition(
    context: &dyn DialogueContext,
    condition: ConditionRef<'_>,
) -> Result<bool, DialogueError> {
    match condition.view()? {
        ConditionView::Call(call) => evaluate_condition_call(context, call),
        ConditionView::And(expressions) => {
            if expressions.len() == 0 {
                return Err(malformed(
                    "condition `and` expression has no children".to_owned(),
                ));
            }

            for expression in expressions {
                if !evaluate_condition(context, expression)? {
                    return Ok(false);
                }
            }

            Ok(true)
        }
        ConditionView::Or(expressions) => {
            if expressions.len() == 0 {
                return Err(malformed(
                    "condition `or` expression has no children".to_owned(),
                ));
            }

            for expression in expressions {
                if evaluate_condition(context, expression)? {
                    return Ok(true);
                }
            }

            Ok(false)
        }
        ConditionView::Not(expression) => Ok(!evaluate_condition(context, expression)?),
    }
}

pub(super) fn evaluate_condition_call(
    context: &dyn DialogueContext,
    call: CallView<'_>,
) -> Result<bool, DialogueError> {
    let query = ConditionQuery::boolean(call.function, call.args);
    match evaluate_condition_value(context, call, query)? {
        ConditionValue::Bool(value) => Ok(value),
        value => Err(DialogueError::ConditionResultTypeMismatch {
            function: call.function.to_owned(),
            expected: ConditionExpectedType::Bool,
            actual: value.kind(),
        }),
    }
}

pub(super) fn evaluate_enum_condition<'a>(
    context: &dyn DialogueContext,
    call: CallView<'a>,
    arms: Rows<'a, MatchArmView<'a>>,
) -> Result<String, DialogueError> {
    let query = ConditionQuery::enumeration(call.function, call.args, arms);
    match evaluate_condition_value(context, call, query)? {
        ConditionValue::EnumVariant(value) => Ok(value),
        value => Err(DialogueError::ConditionResultTypeMismatch {
            function: call.function.to_owned(),
            expected: ConditionExpectedType::Enum,
            actual: value.kind(),
        }),
    }
}

fn evaluate_condition_value(
    context: &dyn DialogueContext,
    call: CallView<'_>,
    query: ConditionQuery<'_>,
) -> Result<ConditionValue, DialogueError> {
    context
        .evaluate_condition(query)
        .map_err(|error| DialogueError::ConditionEvaluationFailed {
            function: call.function.to_owned(),
            reason: error.reason().to_owned(),
            kind: error.kind(),
        })
}
