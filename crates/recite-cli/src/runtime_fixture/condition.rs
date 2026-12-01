use recite_runtime::{
    ConditionValue,
    preview::{PreviewConditionRequest, PreviewInputRevision},
};

use super::fixture::{FixtureConditionValue, RuntimeFixture};
use super::preview_driver::MissingCondition;
use super::trace::{TraceScalar, condition_query_text};

pub(super) fn make_inputs_revision() -> PreviewInputRevision {
    // Fixture data and its provider are loaded once per command and remain immutable during a run.
    PreviewInputRevision::new(0)
}

pub(super) fn condition_answer(
    fixture: &RuntimeFixture,
    request: &PreviewConditionRequest,
) -> Result<recite_runtime::preview::ConditionAnswer, MissingCondition> {
    let arguments = request
        .query()
        .arguments()
        .iter()
        .map(TraceScalar::from)
        .collect::<Vec<_>>();
    let query = condition_query_text(request.query().function(), &arguments);
    let Some(value) = fixture.conditions.get(&query) else {
        return Err(MissingCondition {
            function: request.query().function().to_owned(),
            query,
        });
    };
    let answer = match (request.query().expected_type(), value) {
        (recite_runtime::ConditionExpectedType::Bool, FixtureConditionValue::Bool(value)) => {
            recite_runtime::preview::ConditionAnswer::Value(ConditionValue::Bool(*value))
        }
        (recite_runtime::ConditionExpectedType::Enum, FixtureConditionValue::Enum { r#enum }) => {
            recite_runtime::preview::ConditionAnswer::Value(ConditionValue::EnumVariant(
                r#enum.clone(),
            ))
        }
        (recite_runtime::ConditionExpectedType::Bool, FixtureConditionValue::Enum { r#enum }) => {
            recite_runtime::preview::ConditionAnswer::Value(ConditionValue::EnumVariant(
                r#enum.clone(),
            ))
        }
        (recite_runtime::ConditionExpectedType::Enum, FixtureConditionValue::Bool(value)) => {
            recite_runtime::preview::ConditionAnswer::Value(ConditionValue::Bool(*value))
        }
    };
    Ok(answer)
}
