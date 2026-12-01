use std::collections::VecDeque;
use std::convert::Infallible;
use std::ops::ControlFlow;
use std::time::Instant;

use recite_core::compiled::CompiledDialogue;
use recite_core::{ChoiceId, EffectId};
use recite_runtime::DialogueSession;
use recite_runtime::preview::{
    ConditionAnswer, PreviewConditionRequestId, PreviewEvent, PreviewInputs, PreviewOptions,
    PreviewSession, PreviewTrace,
};

use super::condition::{condition_answer, make_inputs_revision};
use super::fixture::RuntimeFixture;
use super::metrics::{RuntimeMetricsCollector, record_session_size};
use super::projection::{RuntimeExecution, project_event};
use super::prompt::{PromptCardinality, PromptIdentity, select_fixture_choice};
use super::trace::{TraceDocument, TraceEffect, TraceEvent, trace_effect};
use super::transcript::RunTranscript;
use crate::dialogue_locale::DialogueTraversalPreview;
use crate::error::CliError;
use crate::i18n::Messages;

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct RuntimeFixtureOptions {
    pub(crate) metrics: bool,
}

pub(crate) fn trace_document(execution: RuntimeExecution) -> super::TraceDocument {
    execution.trace
}

// Wall-clock duration is intentionally opt-in trace instrumentation; the default trace is
// deterministic and contains no timing data.
#[allow(
    clippy::disallowed_methods,
    reason = "metrics timing stays outside the trace contract"
)]
fn metrics_now() -> Instant {
    Instant::now()
}

/// Receives a fixture run's events in presentation order, and each runtime operation as it
/// completes.
pub(super) trait FixtureObserver {
    /// Why the observer may end a run early; `Infallible` when it never does.
    type Stop;

    fn event(&mut self, event: &PreviewEvent, trace: &PreviewTrace) -> Result<(), CliError>;

    fn operation(&mut self, session: &DialogueSession)
    -> Result<ControlFlow<Self::Stop>, CliError>;
}

pub(super) enum RunEnd<S> {
    Ended,
    Stopped(S),
}

/// A run that ended without reaching the end of the scene.
pub(super) enum DriveError {
    MissingCondition(MissingCondition),
    Cli(Box<CliError>),
}

/// The fixture has no `[conditions]` answer for a query the runtime asked.
pub(super) struct MissingCondition {
    pub(super) function: String,
    pub(super) query: String,
}

impl From<MissingCondition> for DriveError {
    fn from(missing: MissingCondition) -> Self {
        Self::MissingCondition(missing)
    }
}

impl From<CliError> for DriveError {
    fn from(error: CliError) -> Self {
        Self::Cli(Box::new(error))
    }
}

impl From<DriveError> for CliError {
    fn from(error: DriveError) -> Self {
        match error {
            DriveError::MissingCondition(MissingCondition { function, query }) => {
                Self::Runtime(recite_runtime::DialogueError::ConditionEvaluationFailed {
                    function,
                    reason: format!("fixture is missing condition `{query}`"),
                    kind: recite_runtime::ConditionEvaluationErrorKind::EvaluationFailed,
                })
            }
            DriveError::Cli(error) => *error,
        }
    }
}

pub(super) fn preview_options(preview: Option<DialogueTraversalPreview<'_>>) -> PreviewOptions {
    preview.map_or_else(PreviewOptions::new, |preview| {
        PreviewOptions::new().with_locale(preview.locale().clone())
    })
}

pub(crate) fn execute_runtime_fixture(
    asset: &CompiledDialogue,
    block: &str,
    fixture: &RuntimeFixture,
    dialogue_preview: Option<DialogueTraversalPreview<'_>>,
    dialogue_locale_fallbacks: Option<Vec<String>>,
    options: RuntimeFixtureOptions,
    messages: &Messages,
) -> Result<RuntimeExecution, CliError> {
    let inputs = make_inputs(dialogue_preview, fixture);
    let mut session = PreviewSession::new(asset, Some(block), preview_options(dialogue_preview))?;
    let prompt_cardinality = PromptCardinality::new(asset)?;
    let mut projection = Projection {
        asset,
        prompt_cardinality: &prompt_cardinality,
        messages,
        run: RunTranscript::default(),
        trace_events: Vec::new(),
        final_deferred_effects: Vec::new(),
        metrics: options.metrics.then(RuntimeMetricsCollector::default),
    };
    record_session_size(projection.metrics.as_mut(), asset, session.session())?;
    let metrics_started_at = options.metrics.then(metrics_now);

    match drive(
        &mut session,
        fixture,
        inputs,
        &prompt_cardinality,
        &mut projection,
    )? {
        RunEnd::Ended => {}
        RunEnd::Stopped(never) => match never {},
    }

    let Projection {
        run,
        trace_events,
        final_deferred_effects,
        metrics,
        ..
    } = projection;
    let metrics = metrics.map(|metrics| {
        metrics.finish(
            trace_events.len(),
            session.trace().localized_lookups().count(),
            metrics_started_at
                .map(|started_at| started_at.elapsed().as_nanos())
                .unwrap_or(0),
        )
    });
    Ok(RuntimeExecution {
        run,
        trace: TraceDocument::new(
            asset.header.asset_id.as_str().to_owned(),
            block.to_owned(),
            session
                .trace()
                .locale()
                .map(|locale| locale.as_str().to_owned()),
            dialogue_locale_fallbacks,
            trace_events,
            final_deferred_effects,
            metrics,
        ),
    })
}

/// Projects a run into the transcript `run` prints and the document `trace` prints.
struct Projection<'a> {
    asset: &'a CompiledDialogue,
    prompt_cardinality: &'a PromptCardinality,
    messages: &'a Messages,
    run: RunTranscript,
    trace_events: Vec<TraceEvent>,
    final_deferred_effects: Vec<TraceEffect>,
    metrics: Option<RuntimeMetricsCollector>,
}

impl FixtureObserver for Projection<'_> {
    type Stop = Infallible;

    fn event(&mut self, event: &PreviewEvent, trace: &PreviewTrace) -> Result<(), CliError> {
        if let PreviewEvent::End { deferred_effects } = event {
            self.final_deferred_effects = deferred_effects.iter().map(trace_effect).collect();
        }
        project_event(
            event,
            trace,
            self.prompt_cardinality,
            &mut self.run,
            &mut self.trace_events,
            self.metrics.as_mut(),
            self.messages,
        )
    }

    fn operation(
        &mut self,
        session: &DialogueSession,
    ) -> Result<ControlFlow<Infallible>, CliError> {
        record_session_size(self.metrics.as_mut(), self.asset, session)?;
        Ok(ControlFlow::Continue(()))
    }
}

/// Runs the scene to its end, answering conditions, prompts and blocking effects from the
/// fixture. A missing answer ends the run; nothing is invented in its place. When the observer
/// stops the run, the events already produced are still observed.
pub(super) fn drive<O: FixtureObserver>(
    session: &mut PreviewSession<'_>,
    fixture: &RuntimeFixture,
    inputs: PreviewInputs<'_>,
    prompt_cardinality: &PromptCardinality,
    observer: &mut O,
) -> Result<RunEnd<O::Stop>, DriveError> {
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
                Operation::Answer(request, answer) => session.answer(request, answer, inputs),
                Operation::Choose(choice) => {
                    choice_in_flight = true;
                    session.choose(choice, inputs)
                }
                Operation::Acknowledge(effect) => {
                    session.acknowledge(effect, recite_runtime::EffectAck::Completed)
                }
            };
            stop = observer.operation(session.session())?.break_value();
            pending.extend(output.events().iter().cloned());
        }
        let Some(event) = pending.pop_front() else {
            next = Some(Operation::Step);
            continue;
        };
        if let PreviewEvent::Error(error) = &event {
            return Err(preview_failure(error.clone()).into());
        }
        if choice_in_flight && matches!(event, PreviewEvent::ConditionResult { .. }) {
            deferred_condition_events.push(event.clone());
        } else {
            observer.event(&event, session.trace())?;
        }
        next = match event {
            PreviewEvent::ConditionRequested(request) => Some(Operation::Answer(
                request.id(),
                condition_answer(fixture, &request)?,
            )),
            PreviewEvent::Prompt(prompt) => {
                let block_prompt_count = prompt_cardinality.for_block(prompt.identity().block());
                let identity = PromptIdentity::from_preview(&prompt, block_prompt_count);
                Some(Operation::Choose(select_fixture_choice(
                    fixture,
                    &identity,
                    prompt.choices(),
                    block_prompt_count,
                )?))
            }
            PreviewEvent::EffectRequested(effect)
                if effect.mode == recite_runtime::EffectMode::Blocking =>
            {
                if !fixture.effects.auto_ack_blocking {
                    return Err(CliError::BlockingEffectNeedsAcknowledgement {
                        effect: effect.id.as_str().to_owned(),
                    }
                    .into());
                }
                Some(Operation::Acknowledge(effect.id))
            }
            PreviewEvent::End { .. } => return Ok(RunEnd::Ended),
            PreviewEvent::ChoiceSelected { .. } => {
                choice_in_flight = false;
                for condition in std::mem::take(&mut deferred_condition_events) {
                    observer.event(&condition, session.trace())?;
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
                return Err(CliError::MalformedCompiledAsset {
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
    Answer(PreviewConditionRequestId, ConditionAnswer),
    Choose(ChoiceId),
    Acknowledge(EffectId),
}

fn preview_failure(error: recite_runtime::preview::PreviewError) -> CliError {
    match error {
        recite_runtime::preview::PreviewError::Runtime(
            recite_runtime::DialogueError::MalformedCompiledAsset { reason },
        ) => CliError::MalformedCompiledAsset { reason },
        recite_runtime::preview::PreviewError::Runtime(error) => CliError::Runtime(error),
        recite_runtime::preview::PreviewError::ConditionResultTypeMismatch {
            function,
            expected,
            actual,
        } => CliError::Runtime(recite_runtime::DialogueError::ConditionResultTypeMismatch {
            function,
            expected,
            actual,
        }),
        recite_runtime::preview::PreviewError::AssetRevisionFailed { reason } => {
            CliError::MalformedCompiledAsset { reason }
        }
        error => CliError::Preview(error),
    }
}

pub(super) fn make_inputs<'a>(
    preview: Option<DialogueTraversalPreview<'a>>,
    fixture: &'a RuntimeFixture,
) -> PreviewInputs<'a> {
    let inputs = PreviewInputs::new()
        .with_interpolation_values(fixture.interpolation_values())
        .with_revision(make_inputs_revision());
    preview.map_or(inputs, |preview| {
        inputs.with_locale_provider(preview.provider())
    })
}
