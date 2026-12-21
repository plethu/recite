//! The replies a fixture gives, and a run's progress through them.

use std::collections::BTreeMap;

use recite_compiler::authoring::{PromptSite, ReplyFailure};
use recite_core::ChoiceId;
use recite_core::compiled::CompiledDialogue;
use recite_runtime::preview::PreviewPrompt;

use crate::error::FixtureError;
use crate::fixture::{FixtureChoice, Supplied};
use crate::prompt::{PromptCardinality, select_keyed_choice};
use crate::turns::Turns;

#[derive(Debug)]
pub(crate) enum Replies {
    /// `[dialogue] choices`: one for each prompt the run reaches, in order.
    InPlayOrder(Vec<ChoiceId>),
    /// The `[choices]` table, keyed by line or block ID.
    ByPrompt(BTreeMap<String, Supplied<FixtureChoice>>),
}

impl Default for Replies {
    fn default() -> Self {
        Self::InPlayOrder(Vec::new())
    }
}

pub(crate) enum RepliesLeft<'f> {
    InPlayOrder {
        listed: &'f [ChoiceId],
        taken: usize,
    },
    ByPrompt {
        choices: &'f BTreeMap<String, Supplied<FixtureChoice>>,
        turns: Turns,
    },
}

impl<'f> RepliesLeft<'f> {
    pub(crate) fn new(replies: &'f Replies) -> Self {
        match replies {
            Replies::InPlayOrder(listed) => Self::InPlayOrder { listed, taken: 0 },
            Replies::ByPrompt(choices) => Self::ByPrompt {
                choices,
                turns: Turns::default(),
            },
        }
    }

    pub(crate) fn next(
        &mut self,
        prompt: &PreviewPrompt,
        prompts: &PromptCardinality<'_>,
    ) -> Result<ChoiceId, FixtureError> {
        match self {
            Self::ByPrompt { choices, turns } => {
                select_keyed_choice(choices, prompt, prompts, turns)
            }
            Self::InPlayOrder { listed, taken } => {
                let reply = take(listed, *taken, prompt, prompts.asset())?;
                *taken += 1;
                Ok(reply)
            }
        }
    }
    pub(crate) fn finish(&self) -> Result<(), FixtureError> {
        match self {
            Self::InPlayOrder { listed, taken } if *taken < listed.len() => {
                Err(ReplyFailure::LeftOver {
                    replies: listed[*taken..].to_vec(),
                }
                .into())
            }
            Self::InPlayOrder { .. } | Self::ByPrompt { .. } => Ok(()),
        }
    }
}

fn take(
    listed: &[ChoiceId],
    taken: usize,
    prompt: &PreviewPrompt,
    asset: &CompiledDialogue,
) -> Result<ChoiceId, FixtureError> {
    let choices = prompt.choices();
    let Some(reply) = listed.get(taken) else {
        let earlier = listed
            .iter()
            .filter(|reply| choices.iter().any(|choice| choice.id == **reply))
            .count();
        return Err(ReplyFailure::UsedUp {
            prompt: site(prompt, asset)?,
            listed: earlier,
        }
        .into());
    };
    match choices.iter().find(|choice| choice.id == *reply) {
        Some(choice) if choice.availability.is_available() => Ok(reply.clone()),
        Some(_) => Err(ReplyFailure::Unavailable {
            prompt: site(prompt, asset)?,
            reply: reply.clone(),
        }
        .into()),
        None => Err(ReplyFailure::NotOffered {
            prompt: site(prompt, asset)?,
            reply: reply.clone(),
            offered_at: PromptSite::offering(asset, reply).map(|site| site.location),
        }
        .into()),
    }
}

fn site(prompt: &PreviewPrompt, asset: &CompiledDialogue) -> Result<PromptSite, FixtureError> {
    prompt
        .choices()
        .first()
        .and_then(|choice| PromptSite::offering(asset, &choice.id))
        .ok_or_else(|| FixtureError::MalformedAsset {
            reason: format!(
                "a prompt in block `{}` has no source location",
                prompt.identity().block()
            ),
        })
}
