use std::ops::ControlFlow;

use recite_compiler::authoring::{
    FixtureIdentity, FixtureRun, Observation, RunFailure, RunOutcome,
};
use recite_core::compiled::CompiledDialogue;
use recite_runtime::preview::{PreviewEvent, PreviewSession, PreviewTrace};
use recite_runtime::{DialogueSession, TraversalStep};

use super::fixture::RuntimeFixture;
use super::preview_driver::{
    DriveError, FixtureObserver, RunEnd, drive, make_inputs, preview_options,
};
use super::prompt::PromptCardinality;
use crate::dialogue_locale::DialogueTraversalPreview;
use crate::error::CliError;

/// Runs one fixture for coverage. A run that fails or reaches `step_limit` still reports what it
/// reached; only a scene that cannot start is an error.
pub(crate) fn observe_fixture_run(
    asset: &CompiledDialogue,
    block: &str,
    fixture: &RuntimeFixture,
    identity: FixtureIdentity,
    dialogue_preview: Option<DialogueTraversalPreview<'_>>,
    step_limit: usize,
) -> Result<FixtureRun, CliError> {
    let inputs = make_inputs(dialogue_preview, fixture);
    let mut session = PreviewSession::new(asset, Some(block), preview_options(dialogue_preview))?;
    let prompt_cardinality = PromptCardinality::new(asset)?;
    let mut observer = CoverageObserver {
        observations: Vec::new(),
        steps: 0,
        limit: step_limit,
    };
    let outcome = match drive(
        &mut session,
        fixture,
        inputs,
        &prompt_cardinality,
        &mut observer,
    ) {
        Ok(RunEnd::Ended) => RunOutcome::Completed,
        Ok(RunEnd::Stopped(())) => RunOutcome::StoppedAtLimit { limit: step_limit },
        Err(DriveError::MissingCondition(missing)) => {
            RunOutcome::Failed(RunFailure::MissingCondition {
                query: missing.query,
            })
        }
        Err(DriveError::Cli(error)) => RunOutcome::Failed(match *error {
            CliError::MissingFixtureChoice { prompt_keys } => {
                RunFailure::MissingChoice { prompt_keys }
            }
            CliError::BlockingEffectNeedsAcknowledgement { effect } => {
                RunFailure::UnacknowledgedEffect { effect }
            }
            error => RunFailure::Error {
                message: error.to_string(),
            },
        }),
    };
    let mut observations = observer.observations;
    observations.extend(session.trace().path().iter().filter_map(|step| match step {
        TraversalStep::EnteredBlock(block) => Some(Observation::EnteredBlock(*block)),
        TraversalStep::TookBranch { statement, arm } => Some(Observation::TookBranch {
            statement: *statement,
            arm: *arm,
        }),
        _ => None,
    }));
    Ok(FixtureRun {
        fixture: identity,
        observations,
        outcome,
        steps: observer.steps,
    })
}

struct CoverageObserver {
    observations: Vec<Observation>,
    steps: usize,
    limit: usize,
}

impl FixtureObserver for CoverageObserver {
    type Stop = ();

    fn event(&mut self, event: &PreviewEvent, _trace: &PreviewTrace) -> Result<(), CliError> {
        match event {
            PreviewEvent::Line(line) => self.observations.push(Observation::Line(line.id.clone())),
            PreviewEvent::Prompt(prompt) => {
                self.observations
                    .extend(prompt.line().map(|line| Observation::Line(line.id.clone())));
                self.observations.extend(
                    prompt
                        .choices()
                        .iter()
                        .map(|choice| Observation::Offered(choice.id.clone())),
                );
            }
            PreviewEvent::ChoiceSelected { choice_id, .. } => {
                self.observations
                    .push(Observation::Selected(choice_id.clone()));
            }
            _ => {}
        }
        Ok(())
    }

    fn operation(&mut self, _session: &DialogueSession) -> Result<ControlFlow<()>, CliError> {
        self.steps += 1;
        Ok(if self.steps >= self.limit {
            ControlFlow::Break(())
        } else {
            ControlFlow::Continue(())
        })
    }
}
