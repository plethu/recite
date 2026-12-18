use recite_ui::{UiArg, UiArgs};

use crate::i18n::{Messages, MsgId};

/// A fixture that could not answer what the scene asked.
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
    /// The scene asked a condition again after the last of the fixture's answers to it.
    ConditionAnswersUsedUp {
        query: String,
        answers: usize,
    },
    /// The scene reached a prompt again after the last of the fixture's choices for it.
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
                "the scene asked `{query}` again, but the fixture's [conditions] only has {} for it",
                answer_count(*answers)
            ),
            Self::ChoiceAnswersUsedUp { key, answers } => write!(
                formatter,
                "the scene reached prompt `{key}` again, but the fixture's [choices] only has {} for it",
                answer_count(*answers)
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

fn answer_count(answers: usize) -> String {
    if answers == 1 {
        "1 answer".to_owned()
    } else {
        format!("{answers} answers")
    }
}
