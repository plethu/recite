use recite_core::{
    ChoiceId,
    compiled::{ChoiceRange, CompiledDivertTarget, DialogueRef},
};

use crate::context::DialogueContext;
use crate::event::{DialogueChoice, DialogueEvent};
use crate::session::{PendingPromptChoice, SessionPhase};
use crate::{DialogueError, DialogueSession};

use super::AssetView;
use super::advance::next_with_locale;
use super::availability::choice_availability;
use super::flow::{enter_block, finish_scene};
use super::output::{LocaleLookup, LocaleResolution, dialogue_choice};

pub fn choose<'a>(
    asset: impl Into<DialogueRef<'a>>,
    session: &mut DialogueSession,
    choice_id: ChoiceId,
    context: &dyn DialogueContext,
) -> Result<DialogueEvent, DialogueError> {
    choose_with_locale(
        asset.into(),
        session,
        choice_id,
        context,
        LocaleLookup::source(),
    )
}

/// Selects a pending choice with explicit locale resolution options.
///
/// Use [`LocaleResolution::new`] for source-text output, or attach a locale
/// provider and optional variant to resolve text against the session locale.
pub fn choose_with<'a>(
    asset: impl Into<DialogueRef<'a>>,
    session: &mut DialogueSession,
    choice_id: ChoiceId,
    context: &dyn DialogueContext,
    locale_resolution: LocaleResolution<'_>,
) -> Result<DialogueEvent, DialogueError> {
    let locale = session.locale().cloned();

    choose_with_locale(
        asset.into(),
        session,
        choice_id,
        context,
        LocaleLookup::from_resolution(locale.as_ref(), locale_resolution),
    )
}

fn choose_with_locale(
    asset: DialogueRef<'_>,
    session: &mut DialogueSession,
    choice_id: ChoiceId,
    context: &dyn DialogueContext,
    locale: LocaleLookup<'_>,
) -> Result<DialogueEvent, DialogueError> {
    let asset_view = AssetView::new(asset)?;
    asset_view.ensure_session_matches(session)?;

    let prompt = match &session.phase {
        SessionPhase::AwaitingChoice(prompt) => prompt,
        SessionPhase::AwaitingEffect(effect) => {
            return Err(DialogueError::EffectPending {
                effect: effect.request.id.clone(),
            });
        }
        SessionPhase::Running | SessionPhase::Ended => {
            return Err(DialogueError::NoPromptPending { choice: choice_id });
        }
    };
    let Some(choice) = prompt.choices.iter().find(|choice| choice.id == choice_id) else {
        return Err(DialogueError::InvalidChoice {
            choice: choice_id,
            prompt_choices: prompt.choice_ids(),
        });
    };

    if !choice.availability.is_available() {
        return Err(DialogueError::UnavailableChoice {
            choice: choice_id,
            availability: Box::new(choice.availability.clone()),
        });
    }

    let target = choice.target.clone();
    if let CompiledDivertTarget::Block(block_index) = target {
        asset_view.block_at(block_index)?;
    }

    session.phase = SessionPhase::Running;
    session.selected_choice_history.push(choice_id);

    match target {
        CompiledDivertTarget::Block(block_index) => {
            enter_block(asset_view, session, block_index, locale.trace)?;
            next_with_locale(asset, session, context, locale)
        }
        CompiledDivertTarget::End => finish_scene(session),
    }
}

pub(super) struct PromptChoices {
    pub(super) events: Vec<DialogueChoice>,
    pub(super) pending: Vec<PendingPromptChoice>,
}

pub(super) fn prompt_choices(
    asset: AssetView<'_>,
    range: ChoiceRange,
    context: &dyn DialogueContext,
    locale: LocaleLookup<'_>,
) -> Result<PromptChoices, DialogueError> {
    let choices = asset.choices(range)?;
    // ast-grep-ignore: hot-path-allocation -- the prompt's choice events are the host's to keep.
    let mut events = Vec::with_capacity(choices.len());
    // ast-grep-ignore: hot-path-allocation -- the session keeps the pending prompt to resume it.
    let mut pending = Vec::with_capacity(choices.len());

    for choice in choices.iter() {
        let choice = choice?;
        let availability = choice_availability(
            asset,
            choice.availability_requirement,
            choice.availability_requirement_source_text,
            choice.availability_reason_override,
            context,
            locale,
        )?;

        events.push(dialogue_choice(
            asset,
            &choice,
            availability.clone(),
            locale,
        )?);
        pending.push(PendingPromptChoice {
            id: ChoiceId::new(choice.id)?,
            target: choice.target,
            availability,
        });
    }

    Ok(PromptChoices { events, pending })
}

#[cfg(test)]
mod tests;
