use recite_runtime::preview::{PreviewConditionRequest, PreviewConditionResult};

use crate::error::FixtureError;
use crate::fixture::RuntimeFixture;
use crate::query::condition_query;
use crate::turns::Turns;

/// The fixture's value, as written: the runtime reports a value of the wrong type itself.
pub(crate) fn condition_result(
    fixture: &RuntimeFixture,
    request: &PreviewConditionRequest,
    turns: &mut Turns,
) -> Result<PreviewConditionResult, FixtureError> {
    let query = condition_query(request);
    let Some(supplied) = fixture.conditions.get(&query) else {
        return Err(FixtureError::MissingCondition {
            function: request.query().function().to_owned(),
            query,
        });
    };
    let value = match turns.next(&query, supplied) {
        Ok(value) => value.value(),
        Err(listed) => {
            return Err(FixtureError::ConditionValuesUsedUp { query, listed });
        }
    };
    Ok(PreviewConditionResult::Value(value))
}
