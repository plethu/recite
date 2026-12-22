use std::collections::BTreeSet;

use recite_core::{ChoiceId, EffectId};
use recite_runtime::{
    DialogueContext, DialogueError, DialogueEvent, DialogueSession, DialogueSessionOptions,
    EffectAck, LocaleResolution, SessionTraversal, ShownLine, snapshot::encode_session_messagepack,
    start_scene_with_options,
};

use crate::{AdapterError, AdapterErrorKind, AdapterResult, LoadedDialogue};

mod drain;
mod reload;
mod restore;
use drain::{Drained, drain_after_event, drain_from_next};
pub use reload::{ReloadFallback, ReloadOutcome};
pub use restore::{PreparedRestore, RestoreOutcome};

/// Distinguishes traversal errors from a host's fallible output encoding.
#[non_exhaustive]
#[derive(Debug)]
pub enum DriverError<E> {
    Adapter(AdapterError),
    Output(E),
}

impl<E> From<AdapterError> for DriverError<E> {
    fn from(error: AdapterError) -> Self {
        Self::Adapter(error)
    }
}

#[derive(Debug)]
struct ActiveSession {
    asset: LoadedDialogue,
    session: DialogueSession,
}

#[derive(Debug)]
enum SessionState {
    Prepared(ActiveSession),
    Begun(ActiveSession),
}

impl SessionState {
    fn active(&self) -> &ActiveSession {
        match self {
            Self::Prepared(active) | Self::Begun(active) => active,
        }
    }
}

/// Immutable asset and options for one start request.
#[non_exhaustive]
pub struct StartRequest<'a> {
    pub asset: &'a LoadedDialogue,
    pub block_id: Option<&'a str>,
    pub options: DialogueSessionOptions,
}

impl<'a> StartRequest<'a> {
    /// A request to start `asset` at its default block with default session options.
    #[must_use]
    pub fn new(asset: &'a LoadedDialogue) -> Self {
        Self {
            asset,
            block_id: None,
            options: DialogueSessionOptions::default(),
        }
    }
}

/// One session owner. Prepared sessions occupy the owner until ended.
#[derive(Debug, Default)]
pub struct SessionDriver {
    active: Option<SessionState>,
    /// Host observation metadata; never enters runtime snapshots. Restore can
    /// reseed only latest-prompt IDs and selected IDs retained by the snapshot,
    /// not unselected IDs from older prompts.
    observed_choices: BTreeSet<ChoiceId>,
    /// The latest batch's lines, or an earlier batch's if it had none.
    shown_lines: Vec<ShownLine>,
}

impl SessionDriver {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    #[must_use]
    pub fn has_active_session(&self) -> bool {
        self.active.is_some()
    }

    #[must_use]
    pub fn active_asset(&self) -> Option<&LoadedDialogue> {
        self.active.as_ref().map(|state| &state.active().asset)
    }

    #[must_use]
    pub fn is_prepared(&self) -> bool {
        matches!(self.active, Some(SessionState::Prepared(_)))
    }

    pub fn prepare(&mut self, request: StartRequest<'_>) -> AdapterResult<()> {
        if self.has_active_session() {
            return Err(AdapterError::new(AdapterErrorKind::SessionAlreadyActive));
        }
        let session =
            start_scene_with_options(request.asset.dialogue(), request.block_id, request.options)?;
        self.clear_presented();
        self.active = Some(SessionState::Prepared(ActiveSession {
            asset: request.asset.clone(),
            session,
        }));
        Ok(())
    }

    pub fn begin(
        &mut self,
        context: &dyn DialogueContext,
        resolution: LocaleResolution<'_>,
    ) -> AdapterResult<Vec<DialogueEvent>> {
        collapse(self.begin_with(context, resolution, Ok::<_, !>))
    }

    /// Commits the initial traversal only after `encode` succeeds.
    pub fn begin_with<T, E>(
        &mut self,
        context: &dyn DialogueContext,
        resolution: LocaleResolution<'_>,
        encode: impl FnOnce(Vec<DialogueEvent>) -> Result<T, E>,
    ) -> Result<T, DriverError<E>> {
        if !self.is_prepared() {
            return Err(AdapterError::new(if self.has_active_session() {
                AdapterErrorKind::SessionAlreadyActive
            } else {
                AdapterErrorKind::NoActiveSession
            })
            .into());
        }
        self.run_active(context, resolution, encode, |_, _, _| Ok(None))
    }

    pub fn start(
        &mut self,
        request: StartRequest<'_>,
        context: &dyn DialogueContext,
        resolution: LocaleResolution<'_>,
    ) -> AdapterResult<Vec<DialogueEvent>> {
        collapse(self.start_with(request, context, resolution, Ok::<_, !>))
    }

    pub fn start_with<T, E>(
        &mut self,
        request: StartRequest<'_>,
        context: &dyn DialogueContext,
        resolution: LocaleResolution<'_>,
        encode: impl FnOnce(Vec<DialogueEvent>) -> Result<T, E>,
    ) -> Result<T, DriverError<E>> {
        self.prepare(request)?;
        let result = self.begin_with(context, resolution, encode);
        if result.is_err() {
            self.active = None;
            self.clear_presented();
        }
        result
    }

    pub fn select_choice(
        &mut self,
        choice: ChoiceId,
        context: &dyn DialogueContext,
        resolution: LocaleResolution<'_>,
    ) -> AdapterResult<Vec<DialogueEvent>> {
        collapse(self.select_choice_with(choice, context, resolution, Ok::<_, !>))
    }

    pub fn select_choice_with<T, E>(
        &mut self,
        choice: ChoiceId,
        context: &dyn DialogueContext,
        resolution: LocaleResolution<'_>,
        encode: impl FnOnce(Vec<DialogueEvent>) -> Result<T, E>,
    ) -> Result<T, DriverError<E>> {
        let previously_observed = self.observed_choices.contains(&choice);
        self.run_active(context, resolution, encode, |asset, session, resolution| {
            session
                .choose_with(asset, choice, context, resolution)
                .map(Some)
                .map_err(|error| classify_choice_error(error, previously_observed))
        })
    }

    /// Re-checks the waiting prompt's conditions after the game changes state, and returns the
    /// prompt with the availability they give now.
    pub fn recheck_prompt(
        &mut self,
        context: &dyn DialogueContext,
        resolution: LocaleResolution<'_>,
    ) -> AdapterResult<Vec<DialogueEvent>> {
        collapse(self.recheck_prompt_with(context, resolution, Ok::<_, !>))
    }

    pub fn recheck_prompt_with<T, E>(
        &mut self,
        context: &dyn DialogueContext,
        resolution: LocaleResolution<'_>,
        encode: impl FnOnce(Vec<DialogueEvent>) -> Result<T, E>,
    ) -> Result<T, DriverError<E>> {
        self.run_active(context, resolution, encode, |asset, session, resolution| {
            Ok(Some(
                session.recheck_prompt_with(asset, context, resolution)?,
            ))
        })
    }

    pub fn acknowledge_effect(
        &mut self,
        effect: EffectId,
        ack: EffectAck,
        context: &dyn DialogueContext,
        resolution: LocaleResolution<'_>,
    ) -> AdapterResult<Vec<DialogueEvent>> {
        collapse(self.acknowledge_effect_with(effect, ack, context, resolution, Ok::<_, !>))
    }

    pub fn acknowledge_effect_with<T, E>(
        &mut self,
        effect: EffectId,
        ack: EffectAck,
        context: &dyn DialogueContext,
        resolution: LocaleResolution<'_>,
        encode: impl FnOnce(Vec<DialogueEvent>) -> Result<T, E>,
    ) -> Result<T, DriverError<E>> {
        self.run_active(context, resolution, encode, |_, session, _| {
            session.acknowledge_effect(effect, ack)?;
            Ok(None)
        })
    }

    pub fn snapshot(&self) -> AdapterResult<Vec<u8>> {
        let active = self.active.as_ref().ok_or_else(no_active)?.active();
        encode_session_messagepack(active.asset.dialogue(), &active.session)
            .map_err(AdapterError::from)
    }

    pub fn end_session(&mut self) -> AdapterResult<()> {
        let result = self.active.take().map(|_| ()).ok_or_else(no_active);
        if result.is_ok() {
            self.clear_presented();
        }
        result
    }

    fn run_active<T, E>(
        &mut self,
        context: &dyn DialogueContext,
        resolution: LocaleResolution<'_>,
        encode: impl FnOnce(Vec<DialogueEvent>) -> Result<T, E>,
        first: impl FnOnce(
            &recite_core::compiled::CompiledDialogue,
            &mut SessionTraversal<'_>,
            LocaleResolution<'_>,
        ) -> AdapterResult<Option<DialogueEvent>>,
    ) -> Result<T, DriverError<E>> {
        let state = self.active.as_mut().ok_or_else(no_active)?;
        let (SessionState::Prepared(active) | SessionState::Begun(active)) = state;
        let asset = active.asset.dialogue();
        let (output, observed, lines) = active.session.try_traverse(|trial| {
            let first_event = first(asset, trial, resolution)?;
            let Drained { events, lines } = match first_event {
                Some(event) => drain_after_event(asset, trial, context, resolution, event)?,
                None => drain_from_next(asset, trial, context, resolution)?,
            };
            let observed = prompt_choices(&events);
            let output = encode(events).map_err(DriverError::Output)?;
            Ok::<_, DriverError<E>>((output, observed, lines))
        })?;
        let old = self.active.take().ok_or_else(no_active)?;
        let (SessionState::Prepared(active) | SessionState::Begun(active)) = old;
        self.active = Some(SessionState::Begun(active));
        self.observed_choices.extend(observed);
        if !lines.is_empty() {
            self.shown_lines = lines;
        }
        Ok(output)
    }

    fn clear_presented(&mut self) {
        self.observed_choices.clear();
        self.shown_lines.clear();
    }
}

fn prompt_choices(events: &[DialogueEvent]) -> BTreeSet<ChoiceId> {
    events
        .iter()
        .filter_map(|event| match event {
            DialogueEvent::Prompt { choices, .. } => {
                Some(choices.iter().map(|choice| choice.id.clone()))
            }
            _ => None,
        })
        .flatten()
        .collect()
}

fn classify_choice_error(error: DialogueError, previously_observed: bool) -> AdapterError {
    match error {
        DialogueError::InvalidChoice { .. } | DialogueError::NoPromptPending { .. } => {
            AdapterError::with_detail(
                if previously_observed {
                    AdapterErrorKind::StaleChoice
                } else {
                    AdapterErrorKind::InvalidChoice
                },
                error.to_string(),
            )
        }
        other => other.into(),
    }
}

fn no_active() -> AdapterError {
    AdapterError::new(AdapterErrorKind::NoActiveSession)
}

impl<E: std::fmt::Display> std::fmt::Display for DriverError<E> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Adapter(error) => error.fmt(f),
            Self::Output(error) => error.fmt(f),
        }
    }
}

impl<E: std::error::Error + 'static> std::error::Error for DriverError<E> {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Adapter(error) => Some(error),
            Self::Output(error) => Some(error),
        }
    }
}

fn collapse<T>(result: Result<T, DriverError<!>>) -> AdapterResult<T> {
    match result {
        Ok(value) => Ok(value),
        Err(DriverError::Adapter(error)) => Err(error),
    }
}
