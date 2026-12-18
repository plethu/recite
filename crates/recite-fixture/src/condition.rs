use recite_runtime::ConditionValue;
use recite_runtime::preview::{ConditionAnswer, PreviewConditionRequest};

use crate::error::FixtureError;
use crate::fixture::{FixtureConditionValue, RuntimeFixture};
use crate::query::condition_query;
use crate::turns::Turns;

/// The fixture's answer, as written: the runtime reports an answer of the wrong type itself.
pub(crate) fn condition_answer(
    fixture: &RuntimeFixture,
    request: &PreviewConditionRequest,
    turns: &mut Turns,
) -> Result<ConditionAnswer, FixtureError> {
    let query = condition_query(request);
    let Some(answers) = fixture.conditions.get(&query) else {
        return Err(FixtureError::MissingCondition {
            function: request.query().function().to_owned(),
            query,
        });
    };
    let value = match turns.next(&query, answers) {
        Ok(FixtureConditionValue::Bool(value)) => ConditionValue::Bool(*value),
        Ok(FixtureConditionValue::Enum { r#enum }) => ConditionValue::EnumVariant(r#enum.clone()),
        Err(answers) => {
            return Err(FixtureError::ConditionAnswersUsedUp { query, answers });
        }
    };
    Ok(ConditionAnswer::Value(value))
}
