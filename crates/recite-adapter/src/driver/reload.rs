//! Move the active session onto a rebuilt revision of its asset.

use recite_core::BlockId;
use recite_runtime::{
    DialogueContext, DialogueEvent, LocaleResolution, render_shown_lines,
    resume::{
        PromptResume, ResumeFallbackReason, ResumeOptions, ResumeReport, SessionResume,
        reload_session,
    },
};

use super::{
    ActiveSession, DriverError, SessionDriver, SessionState, collapse, no_active, prompt_choices,
};
use crate::{AdapterError, AdapterErrorKind, AdapterResult, LoadedDialogue};

/// What reloading the active session's asset did to it.
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq)]
pub enum ReloadOutcome<T> {
    /// The session already plays this revision, or has ended.
    Unchanged,
    /// The session plays the new revision from the same point. `output` is what the host is
    /// already showing, as it reads now: the latest lines, then the waiting prompt.
    Reloaded { report: ResumeReport, output: T },
    /// The session's place isn't in the new revision, so it keeps playing the old one.
    Fallback(ReloadFallback),
}

/// Why a session stayed on the revision it was playing. Its effects are left out, because they
/// still belong to the running session.
#[non_exhaustive]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ReloadFallback {
    pub reason: ResumeFallbackReason,
    /// The block the session is in.
    pub block_id: BlockId,
    /// Whether the new revision still has that block, to start again from.
    pub block_available: bool,
}

impl SessionDriver {
    /// Moves the active session onto `asset`, a rebuilt revision of the one it plays. `options`
    /// bounds how far it may move. On an error the session keeps playing the old revision.
    ///
    /// Output repeats line and choice IDs the host has seen, so replace their text rather than
    /// adding to it. Lines since removed are left out. Effects are never emitted again.
    pub fn reload(
        &mut self,
        asset: &LoadedDialogue,
        options: &ResumeOptions,
        context: &dyn DialogueContext,
        resolution: LocaleResolution<'_>,
    ) -> AdapterResult<ReloadOutcome<Vec<DialogueEvent>>> {
        collapse(self.reload_with(asset, options, context, resolution, Ok::<_, !>))
    }

    /// [`reload`](Self::reload), moving the session only after `encode` succeeds.
    pub fn reload_with<T, E>(
        &mut self,
        asset: &LoadedDialogue,
        options: &ResumeOptions,
        context: &dyn DialogueContext,
        resolution: LocaleResolution<'_>,
        encode: impl FnOnce(Vec<DialogueEvent>) -> Result<T, E>,
    ) -> Result<ReloadOutcome<T>, DriverError<E>> {
        let state = self.active.as_ref().ok_or_else(no_active)?;
        let active = state.active();
        if active.session.is_ended()
            || active.asset.content_fingerprint()? == asset.content_fingerprint()?
        {
            return Ok(ReloadOutcome::Unchanged);
        }
        let resumed = reload_session(
            active.asset.dialogue(),
            &active.session,
            asset.dialogue(),
            options,
        )
        .map_err(AdapterError::from)?;
        let (mut session, report) = match resumed {
            SessionResume::Resumed { session, report } => (session, report),
            SessionResume::Fallback(fallback) => {
                return Ok(ReloadOutcome::Fallback(ReloadFallback {
                    reason: fallback.reason,
                    block_id: fallback.block_id,
                    block_available: fallback.block_available,
                }));
            }
            _ => {
                return Err(AdapterError::with_detail(
                    AdapterErrorKind::StaleOrIncompatibleAsset,
                    "unsupported resume outcome",
                )
                .into());
            }
        };
        let begun = matches!(state, SessionState::Begun(_));
        let mut events = Vec::new();
        if begun {
            let lines = render_shown_lines(
                asset.dialogue(),
                &self.shown_lines,
                session.locale(),
                resolution,
            )
            .map_err(AdapterError::from)?;
            events.extend(lines.into_iter().map(DialogueEvent::Line));
            if report.prompt != PromptResume::None {
                let prompt =
                    recite_runtime::next_with(asset.dialogue(), &mut session, context, resolution)
                        .map_err(AdapterError::from)?;
                events.push(prompt);
            }
        }
        let observed = prompt_choices(&events);
        let output = encode(events).map_err(DriverError::Output)?;
        let moved = ActiveSession {
            asset: asset.clone(),
            session,
        };
        self.active = Some(if begun {
            SessionState::Begun(moved)
        } else {
            SessionState::Prepared(moved)
        });
        self.observed_choices.extend(observed);
        Ok(ReloadOutcome::Reloaded { report, output })
    }
}
