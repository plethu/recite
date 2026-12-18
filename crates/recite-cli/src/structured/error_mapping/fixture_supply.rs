//! The structured error for a fixture with no usable value or choice for a condition or prompt.
use std::path::Path;

use super::{ErrorCategory, ErrorCode, ErrorDetails, ErrorOperation, ErrorParts, fixture_details};
use crate::error::FixtureSupplyError;

pub(super) fn parts<'a>(
    error: &FixtureSupplyError,
    fallback_operation: ErrorOperation,
    fallback_path: Option<&'a Path>,
) -> ErrorParts<'a> {
    match error {
        FixtureSupplyError::ChoiceIndexOutOfRange {
            index,
            choice_count,
            prompt_keys,
        } => fixture_details(
            ErrorCode::FixtureChoiceIndexOutOfRange,
            fallback_path,
            ErrorDetails::FixtureChoiceIndex {
                index: *index,
                choice_count: *choice_count,
                prompt_keys: prompt_keys.clone(),
            },
        ),
        FixtureSupplyError::ChoiceNotInPrompt {
            choice,
            prompt_keys,
        } => fixture_details(
            ErrorCode::FixtureChoiceNotInPrompt,
            fallback_path,
            ErrorDetails::FixtureChoice {
                choice: choice.clone(),
                prompt_keys: prompt_keys.clone(),
            },
        ),
        FixtureSupplyError::AmbiguousChoice {
            block,
            prompt_count,
        } => fixture_details(
            ErrorCode::AmbiguousFixtureChoice,
            fallback_path,
            ErrorDetails::AmbiguousFixture {
                block: block.clone(),
                prompt_count: *prompt_count,
            },
        ),
        FixtureSupplyError::MissingChoice { prompt_keys } => fixture_details(
            ErrorCode::MissingFixtureChoice,
            fallback_path,
            ErrorDetails::MissingFixtureChoice {
                prompt_keys: prompt_keys.clone(),
            },
        ),
        FixtureSupplyError::ConditionValuesUsedUp { query, listed } => (
            ErrorCategory::Fixture,
            ErrorCode::FixtureConditionValuesUsedUp,
            fallback_operation,
            fallback_path,
            None,
            Some(ErrorDetails::FixtureConditionValuesUsedUp {
                query: query.clone(),
                listed: *listed,
            }),
        ),
        FixtureSupplyError::ChoicesUsedUp { key, listed } => fixture_details(
            ErrorCode::FixtureChoicesUsedUp,
            fallback_path,
            ErrorDetails::FixtureChoicesUsedUp {
                key: key.clone(),
                listed: *listed,
            },
        ),
    }
}
