use std::collections::VecDeque;
use std::ops::ControlFlow;

use recite_core::compiled::CompiledDialogue;
use recite_core::{ChoiceId, EffectId, LocaleId};
use recite_runtime::localisation::LocaleProvider;
use recite_runtime::preview::{
    PreviewConditionRequestId, PreviewConditionResult, PreviewEvent, PreviewInputRevision,
    PreviewInputs, PreviewOptions, PreviewSession, PreviewTrace,
};
use recite_runtime::{DialogueSession, EffectAck, EffectMode};

use crate::answers::Answers;
use crate::error::FixtureError;
use crate::fixture::RuntimeFixture;
use crate::prompt::PromptCardinality;

/// The locale a run renders in and the catalogues that supply it.
#[derive(Clone, Copy)]
pub struct DialogueTraversalPreview<'a> {
    locale: &'a LocaleId,
    provider: &'a dyn LocaleProvider,
}

impl<'a> DialogueTraversalPreview<'a> {
    #[must_use]
    pub fn new(locale: &'a LocaleId, provider: &'a dyn LocaleProvider) -> Self {
        Self { locale, provider }
    }

    #[must_use]
    pub fn locale(&self) -> &'a LocaleId {
        self.locale
    }

    #[must_use]
    pub fn provider(&self) -> &'a dyn LocaleProvider {
        self.provider
    }
}

/// Starts a preview session at `block` for a fixture run.
pub fn open_session<'a>(
    asset: &'a CompiledDialogue,
    block: &str,
    locale: Option<DialogueTraversalPreview<'_>>,
) -> Result<PreviewSession<'a>, FixtureError> {
    let options = locale.map_or_else(PreviewOptions::new, |locale| {
        PreviewOptions::new().with_locale(locale.locale().clone())
    });
    Ok(PreviewSession::new(asset, Some(block), options)?)
}

impl RuntimeFixture {
    /// The host inputs a run with this fixture supplies on every operation.
    #[must_use]
    pub fn inputs<'a>(&'a self, locale: Option<DialogueTraversalPreview<'a>>) -> PreviewInputs<'a> {
        // Fixture data and its provider are loaded once and stay immutable during a run.
        let inputs = PreviewInputs::new()
            .with_interpolation_values(&self.interpolation_values)
            .with_revision(PreviewInputRevision::new(0));
        locale.map_or(inputs, |locale| {
            inputs.with_locale_provider(locale.provider())
        })
    }
}

/// Receives a fixture run's events in presentation order, and each runtime operation as it
/// completes.
pub trait FixtureObserver {
    /// Why the observer may end a run early; `!` when it never does.
    type Stop;
    type Error;

    fn event(&mut self, event: &PreviewEvent, trace: &PreviewTrace) -> Result<(), Self::Error>;

    fn operation(
        &mut self,
        session: &DialogueSession,
    ) -> Result<ControlFlow<Self::Stop>, Self::Error>;
}

pub enum RunEnd<S> {
    Ended,
    Stopped(S),
}

#[derive(Debug)]
pub enum DriveError<E> {
    Fixture(FixtureError),
    Observer(E),
}

impl<E> From<FixtureError> for DriveError<E> {
    fn from(error: FixtureError) -> Self {
        Self::Fixture(error)
    }
}

/// Runs the scene to its end, resolving conditions, prompts and blocking effects from the
/// fixture. A missing value or choice ends the run; nothing is invented in its place. When the observer
/// stops the run, the events already produced are still observed.
pub fn drive<O: FixtureObserver>(
    session: &mut PreviewSession<'_>,
    fixture: &RuntimeFixture,
    inputs: PreviewInputs<'_>,
    prompts: &PromptCardinality<'_>,
    observer: &mut O,
) -> Result<RunEnd<O::Stop>, DriveError<O::Error>> {
    drive_with(
        session,
        &mut Answers::new(fixture),
        inputs,
        prompts,
        observer,
    )
}

pub(crate) fn drive_with<O: FixtureObserver>(
    session: &mut PreviewSession<'_>,
    answers: &mut Answers<'_>,
    inputs: PreviewInputs<'_>,
    prompts: &PromptCardinality<'_>,
    observer: &mut O,
) -> Result<RunEnd<O::Stop>, DriveError<O::Error>> {
    let mut choice_in_flight = false;
    let mut deferred_condition_events = Vec::new();
    let mut stop = None;
    let mut pending = VecDeque::new();
    let mut next = Some(Operation::Step);

    loop {
        if let Some(operation) = next.take() {
            if let Some(stop) = stop.take() {
                return Ok(RunEnd::Stopped(stop));
            }
            let output = match operation {
                Operation::Step => session.step(inputs),
                Operation::Resolve(request, result) => session.resolve(request, result, inputs),
                Operation::Choose(choice) => {
                    choice_in_flight = true;
                    session.choose(choice, inputs)
                }
                Operation::Acknowledge(effect) => session.acknowledge(effect, EffectAck::Completed),
            };
            stop = observer
                .operation(session.session())
                .map_err(DriveError::Observer)?
                .break_value();
            pending.extend(output.events().iter().cloned());
        }
        let Some(event) = pending.pop_front() else {
            next = Some(Operation::Step);
            continue;
        };
        if let PreviewEvent::Error(error) = &event {
            return Err(FixtureError::Preview(error.clone()).into());
        }
        if choice_in_flight && matches!(event, PreviewEvent::ConditionResult { .. }) {
            deferred_condition_events.push(event.clone());
        } else {
            observer
                .event(&event, session.trace())
                .map_err(DriveError::Observer)?;
        }
        next = match event {
            PreviewEvent::ConditionRequested(request) => Some(Operation::Resolve(
                request.id(),
                answers.condition(&request)?,
            )),
            PreviewEvent::Prompt(prompt) => {
                Some(Operation::Choose(answers.reply(&prompt, prompts)?))
            }
            PreviewEvent::EffectRequested(effect) if effect.mode == EffectMode::Blocking => {
                if !answers.acknowledges_blocking() {
                    return Err(FixtureError::UnacknowledgedEffect {
                        effect: effect.id.as_str().to_owned(),
                    }
                    .into());
                }
                Some(Operation::Acknowledge(effect.id))
            }
            PreviewEvent::End { .. } => {
                answers.finish()?;
                return Ok(RunEnd::Ended);
            }
            PreviewEvent::ChoiceSelected { .. } => {
                choice_in_flight = false;
                for condition in std::mem::take(&mut deferred_condition_events) {
                    observer
                        .event(&condition, session.trace())
                        .map_err(DriveError::Observer)?;
                }
                None
            }
            PreviewEvent::ChoiceAccepted { .. }
            | PreviewEvent::ConditionResult { .. }
            | PreviewEvent::Line(_)
            | PreviewEvent::EffectRequested(_)
            | PreviewEvent::EffectAcknowledged { .. }
            | PreviewEvent::DeferredEffectScheduled(_)
            | PreviewEvent::Restarted { .. }
            | PreviewEvent::Restored
            | PreviewEvent::RestartRequired { .. }
            | PreviewEvent::Error(_) => None,
            _ => {
                return Err(FixtureError::MalformedAsset {
                    reason: "preview emitted an unsupported structured event".to_owned(),
                }
                .into());
            }
        };
    }
}

/// The next thing the driver asks of the preview session.
enum Operation {
    Step,
    Resolve(PreviewConditionRequestId, PreviewConditionResult),
    Choose(ChoiceId),
    Acknowledge(EffectId),
}
