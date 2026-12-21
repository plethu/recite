use recite_compiler::authoring::{ReplyFailure, quoted};
use recite_ui::{UiArg, UiArgs};

use crate::i18n::{Messages, MsgId};

/// A fixture with no usable value or choice for a condition or prompt the run reached.
#[derive(Debug)]
pub(crate) enum FixtureSupplyError {
    Reply(Box<ReplyFailure>),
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
    ConditionValuesUsedUp {
        query: String,
        listed: usize,
    },
    /// A prompt was reached again after the last choice the fixture listed for it.
    ChoicesUsedUp {
        key: String,
        listed: usize,
    },
}

impl std::fmt::Display for FixtureSupplyError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Reply(failure) => failure.fmt(formatter),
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
                "fixture has no choice for this prompt; add a [choices] entry keyed by {}, whose value is the ID of the choice to take",
                prompt_keys.join(" or ")
            ),
            Self::ConditionValuesUsedUp { query, listed } => write!(
                formatter,
                "condition `{query}` was checked again, but the fixture's [conditions] lists only {} for it",
                counted(*listed, "value")
            ),
            Self::ChoicesUsedUp { key, listed } => write!(
                formatter,
                "prompt `{key}` was reached again, but the fixture's [choices] lists only {} for it",
                counted(*listed, "choice")
            ),
        }
    }
}

impl FixtureSupplyError {
    pub(crate) fn to_user_message(&self, messages: &Messages) -> String {
        match self {
            Self::Reply(failure) => reply_failure_text(failure, messages),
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
            Self::ConditionValuesUsedUp { query, listed } => messages.format(
                MsgId::CliErrorFixtureConditionValuesUsedUp,
                [
                    ("query", UiArg::from(query.clone())),
                    ("listed", UiArg::from(*listed)),
                ],
            ),
            Self::ChoicesUsedUp { key, listed } => messages.format(
                MsgId::CliErrorFixtureChoicesUsedUp,
                [
                    ("key", UiArg::from(key.clone())),
                    ("listed", UiArg::from(*listed)),
                ],
            ),
        }
    }
}

pub(crate) fn reply_failure_text(failure: &ReplyFailure, messages: &Messages) -> String {
    let text = |value: String| UiArg::from(value);
    match failure {
        ReplyFailure::NotOffered {
            prompt,
            reply,
            offered_at,
        } => {
            let mut args = UiArgs::from([
                ("at".to_owned(), text(prompt.at())),
                ("choices".to_owned(), text(prompt.offers())),
                ("reply".to_owned(), text(reply.to_string())),
            ]);
            let Some(offered_at) = offered_at else {
                return messages.format_args(MsgId::CliFixtureReplyUnknown, &args);
            };
            args.insert(
                "offered_at".to_owned(),
                text(ReplyFailure::elsewhere(prompt, offered_at)),
            );
            messages.format_args(MsgId::CliFixtureReplyNotOffered, &args)
        }
        ReplyFailure::Unavailable { prompt, reply } => messages.format(
            MsgId::CliFixtureReplyUnavailable,
            [
                ("at", text(prompt.at())),
                ("reply", text(reply.to_string())),
            ],
        ),
        ReplyFailure::UsedUp { prompt, listed: 0 } => messages.format(
            MsgId::CliFixtureRepliesEnded,
            [
                ("at", text(prompt.at())),
                ("choices", text(prompt.offers())),
            ],
        ),
        ReplyFailure::UsedUp { prompt, listed } => messages.format(
            MsgId::CliFixtureRepliesUsedUp,
            [
                ("at", text(prompt.at())),
                ("choices", text(prompt.offers())),
                ("listed", UiArg::from(*listed)),
            ],
        ),
        ReplyFailure::LeftOver { replies } => messages.format(
            MsgId::CliFixtureRepliesLeftOver,
            [("replies", quoted(replies))],
        ),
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
