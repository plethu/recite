use recite_core::{
    ChoiceId,
    compiled::{ChoiceRange, CompiledDivertTarget, DialogueRef},
};

use crate::context::DialogueContext;
use crate::event::{DialogueChoice, DialogueEvent};
use crate::session::{PendingPromptChoice, SessionPhase};
use crate::{DialogueError, DialogueSession};

use super::AssetView;
use super::advance::next_in_asset;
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
    let asset_view = AssetView::matching(asset, session)?;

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

    let destination = match choice.target {
        CompiledDivertTarget::Block(block) => {
            Some((block, asset_view.dialogue().block_statements(block)?))
        }
        CompiledDivertTarget::End => None,
    };

    session.phase = SessionPhase::Running;
    session.selected_choice_history.push(choice_id);

    if let Some((block, statements)) = destination {
        enter_block(session, block, statements, locale.trace);
        next_in_asset(asset_view, session, context, locale)
    } else {
        finish_scene(session)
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
    let choices = asset.dialogue().iter_choices(range)?;
    // ast-grep-ignore: hot-path-allocation -- the prompt's choice events are the host's to keep.
    let mut events = Vec::with_capacity(choices.len());
    // ast-grep-ignore: hot-path-allocation -- the session keeps the pending prompt to resume it.
    let mut pending = Vec::with_capacity(choices.len());

    for choice in choices {
        let choice = choice?;
        let availability = choice_availability(
            asset,
            choice.availability_requirement,
            choice.availability_requirement_source_text,
            choice.availability_reason_override,
            context,
            locale,
        )?;

        let event = dialogue_choice(asset, &choice, availability.clone(), locale)?;
        pending.push(PendingPromptChoice {
            id: event.id.clone(),
            target: choice.target,
            availability,
        });
        events.push(event);
    }

    Ok(PromptChoices { events, pending })
}

#[cfg(test)]
mod tests;
