use recite_runtime::ConditionValue;
use recite_runtime::preview::{ConditionAnswer, PreviewConditionRequest};

use crate::error::FixtureError;
use crate::fixture::{FixtureConditionValue, RuntimeFixture};
use crate::query::condition_query;

/// The fixture's answer, as written: the runtime reports an answer of the wrong type itself.
pub(crate) fn condition_answer(
    fixture: &RuntimeFixture,
    request: &PreviewConditionRequest,
) -> Result<ConditionAnswer, FixtureError> {
    let query = condition_query(request);
    let value = match fixture.conditions.get(&query) {
        Some(FixtureConditionValue::Bool(value)) => ConditionValue::Bool(*value),
        Some(FixtureConditionValue::Enum { r#enum }) => ConditionValue::EnumVariant(r#enum.clone()),
        None => {
            return Err(FixtureError::MissingCondition {
                function: request.query().function().to_owned(),
                query,
            });
        }
    };
    Ok(ConditionAnswer::Value(value))
}
