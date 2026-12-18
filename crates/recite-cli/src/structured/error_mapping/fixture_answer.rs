//! The structured error for a fixture with no usable value or choice for a condition or prompt.
use std::path::Path;

use super::{ErrorCategory, ErrorCode, ErrorDetails, ErrorOperation, ErrorParts, fixture_details};
use crate::error::FixtureAnswerError;

pub(super) fn parts<'a>(
    error: &FixtureAnswerError,
    fallback_operation: ErrorOperation,
    fallback_path: Option<&'a Path>,
) -> ErrorParts<'a> {
    match error {
        FixtureAnswerError::ChoiceIndexOutOfRange {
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
        FixtureAnswerError::ChoiceNotInPrompt {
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
        FixtureAnswerError::AmbiguousChoice {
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
        FixtureAnswerError::MissingChoice { prompt_keys } => fixture_details(
            ErrorCode::MissingFixtureChoice,
            fallback_path,
            ErrorDetails::MissingFixtureChoice {
                prompt_keys: prompt_keys.clone(),
            },
        ),
        FixtureAnswerError::ConditionAnswersUsedUp { query, answers } => (
            ErrorCategory::Fixture,
            ErrorCode::FixtureConditionAnswersUsedUp,
            fallback_operation,
            fallback_path,
            None,
            Some(ErrorDetails::FixtureConditionAnswersUsedUp {
                query: query.clone(),
                answers: *answers,
            }),
        ),
        FixtureAnswerError::ChoiceAnswersUsedUp { key, answers } => fixture_details(
            ErrorCode::FixtureChoiceAnswersUsedUp,
            fallback_path,
            ErrorDetails::FixtureChoiceAnswersUsedUp {
                key: key.clone(),
                answers: *answers,
            },
        ),
    }
}
