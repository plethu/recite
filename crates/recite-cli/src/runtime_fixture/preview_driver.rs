use std::convert::Infallible;
use std::ops::ControlFlow;
use std::time::Instant;

use recite_core::compiled::CompiledDialogue;
use recite_fixture::{
    DialogueTraversalPreview, DriveError, FixtureObserver, PromptCardinality, RunEnd,
    RuntimeFixture, drive, open_session,
};
use recite_runtime::DialogueSession;
use recite_runtime::preview::{PreviewEvent, PreviewTrace};

use super::metrics::{RuntimeMetricsCollector, record_session_size};
use super::projection::{RuntimeExecution, project_event};
use super::trace::{TraceDocument, TraceEffect, TraceEvent, trace_effect};
use super::transcript::RunTranscript;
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

pub(crate) fn execute_runtime_fixture(
    asset: &CompiledDialogue,
    block: &str,
    fixture: &RuntimeFixture,
    dialogue_preview: Option<DialogueTraversalPreview<'_>>,
    dialogue_locale_fallbacks: Option<Vec<String>>,
    options: RuntimeFixtureOptions,
    messages: &Messages,
) -> Result<RuntimeExecution, CliError> {
    let mut session = open_session(asset, block, dialogue_preview)?;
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
        fixture.inputs(dialogue_preview),
        &prompt_cardinality,
        &mut projection,
    ) {
        Ok(RunEnd::Ended) => {}
        Ok(RunEnd::Stopped(never)) => match never {},
        Err(DriveError::Fixture(error)) => return Err(error.into()),
        Err(DriveError::Observer(error)) => return Err(error),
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
    type Error = CliError;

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
