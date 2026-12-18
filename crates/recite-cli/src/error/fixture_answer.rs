use recite_ui::{UiArg, UiArgs};

use crate::i18n::{Messages, MsgId};

/// A fixture with no usable value or choice for a condition or prompt the run reached.
#[derive(Debug)]
pub(crate) enum FixtureAnswerError {
    ChoiceIndexOutOfRange {
        index: usize,
        choice_count: usize,
        prompt_keys: Vec<String>,
    },
    ChoiceNotInPrompt {
        choice: String,
        prompt_keys: Vec<String>,
    },
    AmbiguousChoice {
        block: String,
        prompt_count: usize,
    },
    MissingChoice {
        prompt_keys: Vec<String>,
    },
    /// A condition was checked again after the last value the fixture listed for it.
    ConditionAnswersUsedUp {
        query: String,
        answers: usize,
    },
    /// A prompt was reached again after the last choice the fixture listed for it.
    ChoiceAnswersUsedUp {
        key: String,
        answers: usize,
    },
}

impl std::fmt::Display for FixtureAnswerError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::ChoiceIndexOutOfRange {
                index,
                choice_count,
                prompt_keys,
            } => write!(
                formatter,
                "fixture choice index {index} is out of range for prompt {} with {choice_count} choices; indexes are 1-based",
                prompt_keys.join("|")
            ),
            Self::ChoiceNotInPrompt {
                choice,
                prompt_keys,
            } => write!(
                formatter,
                "fixture choice `{choice}` is not in prompt {}",
                prompt_keys.join("|")
            ),
            Self::AmbiguousChoice {
                block,
                prompt_count,
            } => write!(
                formatter,
                "fixture block choice `{block}` is ambiguous: the block contains {prompt_count} prompts; use a line ID"
            ),
            Self::MissingChoice { prompt_keys } => write!(
                formatter,
                "fixture has no answer for this prompt; add a [choices] entry keyed by {}, whose value is the ID of the choice to take",
                prompt_keys.join(" or ")
            ),
            Self::ConditionAnswersUsedUp { query, answers } => write!(
                formatter,
                "condition `{query}` was checked again, but the fixture's [conditions] lists only {} for it",
                counted(*answers, "value")
            ),
            Self::ChoiceAnswersUsedUp { key, answers } => write!(
                formatter,
                "prompt `{key}` was reached again, but the fixture's [choices] lists only {} for it",
                counted(*answers, "choice")
            ),
        }
    }
}

impl FixtureAnswerError {
    pub(crate) fn to_user_message(&self, messages: &Messages) -> String {
        match self {
            Self::ChoiceIndexOutOfRange {
                index,
                choice_count,
                prompt_keys,
            } => {
                let args = UiArgs::from([
                    ("index".to_owned(), UiArg::from(*index)),
                    ("prompt_keys".to_owned(), UiArg::from(prompt_keys.join("|"))),
                    ("choice_count".to_owned(), UiArg::from(*choice_count)),
                ]);
                messages.format_args(MsgId::CliErrorFixtureChoiceIndex, &args)
            }
            Self::ChoiceNotInPrompt {
                choice,
                prompt_keys,
            } => messages.format(
                MsgId::CliErrorFixtureChoiceNotInPrompt,
                [
                    ("choice", choice.clone()),
                    ("prompt_keys", prompt_keys.join("|")),
                ],
            ),
            Self::AmbiguousChoice {
                block,
                prompt_count,
            } => {
                let args = UiArgs::from([
                    ("block".to_owned(), UiArg::from(block.clone())),
                    ("prompt_count".to_owned(), UiArg::from(*prompt_count)),
                ]);
                messages.format_args(MsgId::CliErrorAmbiguousFixtureChoice, &args)
            }
            Self::MissingChoice { prompt_keys } => messages.format(
                MsgId::CliErrorMissingFixtureChoice,
                [("prompt_keys", prompt_keys.join(" or "))],
            ),
            Self::ConditionAnswersUsedUp { query, answers } => messages.format(
                MsgId::CliErrorFixtureConditionAnswersUsedUp,
                [
                    ("query", UiArg::from(query.clone())),
                    ("answers", UiArg::from(*answers)),
                ],
            ),
            Self::ChoiceAnswersUsedUp { key, answers } => messages.format(
                MsgId::CliErrorFixtureChoiceAnswersUsedUp,
                [
                    ("key", UiArg::from(key.clone())),
                    ("answers", UiArg::from(*answers)),
                ],
            ),
        }
    }
}

/// `count` of `noun`, as "1 value" or "2 values".
fn counted(count: usize, noun: &str) -> String {
    if count == 1 {
        format!("1 {noun}")
    } else {
        format!("{count} {noun}s")
    }
}
