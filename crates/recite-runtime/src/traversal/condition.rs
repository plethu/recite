use recite_core::compiled::{CompiledConditionCall, CompiledConditionExpression, CompiledMatchArm};

use crate::DialogueError;
use crate::context::{ConditionExpectedType, ConditionQuery, ConditionValue, DialogueContext};

use super::malformed;

pub(super) fn evaluate_condition(
    context: &dyn DialogueContext,
    condition: &CompiledConditionExpression,
) -> Result<bool, DialogueError> {
    evaluate_condition_at_depth(context, condition, 0)
}

fn evaluate_condition_at_depth(
    context: &dyn DialogueContext,
    condition: &CompiledConditionExpression,
    depth: usize,
) -> Result<bool, DialogueError> {
    if depth > recite_core::compiled::MAX_COMPILED_CONDITION_DEPTH {
        return Err(DialogueError::ConditionDepthLimitExceeded {
            limit: recite_core::compiled::MAX_COMPILED_CONDITION_DEPTH,
        });
    }

    match condition {
        CompiledConditionExpression::Call(call) => evaluate_condition_call(context, call),
        CompiledConditionExpression::And(expressions) => {
            if expressions.is_empty() {
                return Err(malformed(
                    "condition `and` expression has no children".to_owned(),
                ));
            }

            for expression in expressions {
                if !evaluate_condition_at_depth(context, expression, depth + 1)? {
                    return Ok(false);
                }
            }

            Ok(true)
        }
        CompiledConditionExpression::Or(expressions) => {
            if expressions.is_empty() {
                return Err(malformed(
                    "condition `or` expression has no children".to_owned(),
                ));
            }

            for expression in expressions {
                if evaluate_condition_at_depth(context, expression, depth + 1)? {
                    return Ok(true);
                }
            }

            Ok(false)
        }
        CompiledConditionExpression::Not(expression) => Ok(!evaluate_condition_at_depth(
            context,
            expression,
            depth + 1,
        )?),
    }
}

fn evaluate_condition_call(
    context: &dyn DialogueContext,
    call: &CompiledConditionCall,
) -> Result<bool, DialogueError> {
    let query = ConditionQuery::boolean(&call.function, &call.args);
    match evaluate_condition_value(context, call, query)? {
        ConditionValue::Bool(value) => Ok(value),
        value => Err(DialogueError::ConditionResultTypeMismatch {
            function: call.function.clone(),
            expected: ConditionExpectedType::Bool,
            actual: value.kind(),
        }),
    }
}

pub(super) fn evaluate_enum_condition(
    context: &dyn DialogueContext,
    call: &CompiledConditionCall,
    arms: &[CompiledMatchArm],
) -> Result<String, DialogueError> {
    let query = ConditionQuery::enumeration(&call.function, &call.args, arms);
    match evaluate_condition_value(context, call, query)? {
        ConditionValue::EnumVariant(value) => Ok(value),
        value => Err(DialogueError::ConditionResultTypeMismatch {
            function: call.function.clone(),
            expected: ConditionExpectedType::Enum,
            actual: value.kind(),
        }),
    }
}

fn evaluate_condition_value(
    context: &dyn DialogueContext,
    call: &CompiledConditionCall,
    query: ConditionQuery<'_>,
) -> Result<ConditionValue, DialogueError> {
    context
        .evaluate_condition(query)
        .map_err(|error| DialogueError::ConditionEvaluationFailed {
            function: call.function.clone(),
            reason: error.reason().to_owned(),
            kind: error.kind(),
        })
}
