use std::collections::BTreeMap;

use js_sys::Function;
use recite_adapter::host_output::TaggedValue;
use recite_runtime::{
    ConditionEvaluationError, ConditionEvaluationErrorKind, ConditionQuery, ConditionValue,
    DialogueContext,
};
use wasm_bindgen::{JsCast, JsValue};

use crate::session::to_js;

/// Evaluates conditions by calling the game's JavaScript handlers. A handler receives the tagged
/// arguments and returns a boolean, or the name of a schema enum variant; throwing fails the
/// evaluation with the thrown message.
pub(crate) struct JsConditions<'a> {
    pub(crate) handlers: &'a BTreeMap<String, Function>,
}

impl DialogueContext for JsConditions<'_> {
    fn evaluate_condition(
        &self,
        query: ConditionQuery<'_>,
    ) -> Result<ConditionValue, ConditionEvaluationError> {
        let Some(handler) = self.handlers.get(query.function()) else {
            return Err(failure(
                ConditionEvaluationErrorKind::MissingHandler,
                format!("no handler registered for `{}`", query.function()),
            ));
        };
        let arguments: Vec<TaggedValue> = query.arguments().iter().map(TaggedValue::from).collect();
        let arguments = to_js(&arguments).map_err(|error| {
            failure(
                ConditionEvaluationErrorKind::EvaluationFailed,
                error.to_string(),
            )
        })?;
        let result = handler
            .call1(&JsValue::NULL, &arguments)
            .map_err(|thrown| {
                failure(
                    ConditionEvaluationErrorKind::EvaluationFailed,
                    thrown_message(&thrown),
                )
            })?;
        if let Some(value) = result.as_bool() {
            Ok(ConditionValue::Bool(value))
        } else if let Some(variant) = result.as_string() {
            Ok(ConditionValue::EnumVariant(variant))
        } else {
            Err(failure(
                ConditionEvaluationErrorKind::InvalidResult,
                format!(
                    "the `{}` handler must return a boolean or an enum variant name",
                    query.function()
                ),
            ))
        }
    }
}

fn failure(kind: ConditionEvaluationErrorKind, message: String) -> ConditionEvaluationError {
    ConditionEvaluationError::with_kind(kind, message)
}

fn thrown_message(thrown: &JsValue) -> String {
    thrown.dyn_ref::<js_sys::Error>().map_or_else(
        || {
            thrown
                .as_string()
                .unwrap_or_else(|| "condition handler threw".to_owned())
        },
        |error| String::from(error.message()),
    )
}
