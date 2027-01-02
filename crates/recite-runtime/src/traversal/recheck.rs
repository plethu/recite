//! Re-checking a waiting prompt after the game's state changes.

use recite_core::compiled::{DialogueRef, views::StatementKindView};

use crate::context::DialogueContext;
use crate::event::DialogueEvent;
use crate::session::SessionPhase;
use crate::{DialogueError, DialogueSession};

use super::choice::prompt_choices;
use super::output::{LocaleLookup, LocaleResolution, dialogue_line};
use super::{AssetView, malformed};

/// Evaluates the waiting prompt's `requires=` conditions again and presents the prompt with the
/// availability they give now.
///
/// Call it after the game changes state that a waiting prompt may depend on, such as applying an
/// immediate effect that arrived with the prompt. The session stays at the prompt, and a re-check
/// takes no traversal step, so it doesn't change the IDs of later effects.
pub fn recheck_prompt<'a>(
    asset: impl Into<DialogueRef<'a>>,
    session: &mut DialogueSession,
    context: &dyn DialogueContext,
) -> Result<DialogueEvent, DialogueError> {
    recheck_prompt_with_locale(asset.into(), session, context, LocaleLookup::source())
}

/// Re-checks the waiting prompt with explicit locale resolution options, as
/// [`next_with`](crate::next_with) advances.
pub fn recheck_prompt_with<'a>(
    asset: impl Into<DialogueRef<'a>>,
    session: &mut DialogueSession,
    context: &dyn DialogueContext,
    locale_resolution: LocaleResolution<'_>,
) -> Result<DialogueEvent, DialogueError> {
    let locale = session.locale().cloned();

    recheck_prompt_with_locale(
        asset.into(),
        session,
        context,
        LocaleLookup::from_resolution(locale.as_ref(), locale_resolution),
    )
}

fn recheck_prompt_with_locale(
    asset: DialogueRef<'_>,
    session: &mut DialogueSession,
    context: &dyn DialogueContext,
    locale: LocaleLookup<'_>,
) -> Result<DialogueEvent, DialogueError> {
    let asset_view = AssetView::new(asset)?;
    asset_view.ensure_session_matches(session)?;

    let statement = match &session.phase {
        SessionPhase::AwaitingChoice(prompt) => prompt.statement,
        SessionPhase::AwaitingEffect(effect) => {
            return Err(DialogueError::EffectPending {
                effect: effect.request.id.clone(),
            });
        }
        SessionPhase::Running => return Err(DialogueError::NoPromptToRecheck),
        SessionPhase::Ended => return Err(DialogueError::SessionEnded),
    };
    let StatementKindView::Prompt { line, choices } = &asset_view.statement_at(statement)?.kind
    else {
        return Err(malformed(format!(
            "pending prompt statement {} is not a prompt",
            statement.as_u32()
        )));
    };
    let block = asset_view.block_at(session.current_block)?;
    let line = line
        .map(|line| dialogue_line(asset_view, line, block.default_speaker, locale))
        .transpose()?;
    let rechecked = prompt_choices(asset_view, *choices, context, locale)?;

    if let SessionPhase::AwaitingChoice(prompt) = &mut session.phase {
        prompt.choices = rechecked.pending;
        prompt.reemit_on_next = false;
    }
    Ok(DialogueEvent::Prompt {
        line,
        choices: rechecked.events,
    })
}
