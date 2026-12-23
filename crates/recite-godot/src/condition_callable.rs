//! Evaluates a condition by calling the GDScript callable registered for it.

use godot::builtin::{Callable, GString, VarArray, VarDictionary};
use godot::prelude::*;
use recite_runtime::{ConditionExpectedType, ConditionValue};

use crate::adapter::{AdapterError, AdapterErrorKind, AdapterResult, ConditionCall};
use crate::binding_types::ReciteConditionFailure;

pub(crate) fn evaluate_callable_condition(
    callable: &Callable,
    call: ConditionCall<'_>,
) -> AdapterResult<ConditionValue> {
    if !callable.is_valid() {
        return Err(AdapterError::new(AdapterErrorKind::MissingConditionHandler));
    }

    let query = condition_query_dictionary(call);
    let result = callable.call(&[query.to_variant()]);
    reported_failure(&result)?;
    match call.expected_type() {
        ConditionExpectedType::Bool => result.try_to::<bool>().map(ConditionValue::Bool),
        ConditionExpectedType::Enum => result
            .try_to::<GString>()
            .map(|value| ConditionValue::EnumVariant(value.to_string())),
    }
    .map_err(|error| {
        AdapterError::with_detail(
            AdapterErrorKind::InvalidConditionResult,
            format!("condition callable returned an incompatible value: {error}"),
        )
    })
}

/// An error when the callable returned a `ReciteConditionFailure`.
pub(crate) fn reported_failure(answer: &Variant) -> AdapterResult<()> {
    match answer.try_to::<Gd<ReciteConditionFailure>>() {
        Ok(failure) => Err(AdapterError::with_detail(
            AdapterErrorKind::ConditionEvaluationFailed,
            failure.bind().reason(),
        )),
        Err(_) => Ok(()),
    }
}

fn condition_query_dictionary(call: ConditionCall<'_>) -> VarDictionary {
    let mut dictionary = VarDictionary::new();
    dictionary.set("function", call.function());
    dictionary.set(
        "expected_type",
        match call.expected_type() {
            ConditionExpectedType::Bool => "bool",
            ConditionExpectedType::Enum => "enum",
        },
    );
    let mut args = VarArray::new();
    for arg in call.arguments() {
        let value = crate::convert::argument_dictionary(&arg);
        args.push(&value.to_variant());
    }
    dictionary.set("args", &args.to_variant());
    dictionary
}
