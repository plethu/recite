use std::ops::ControlFlow;

use recite_compiler::authoring::{
    FixtureIdentity, FixtureRun, Observation, RunFailure, RunOutcome,
};
use recite_core::compiled::CompiledDialogue;
use recite_runtime::preview::{PreviewEvent, PreviewTrace};
use recite_runtime::{DialogueSession, TraversalStep};

use crate::drive::{
    DialogueTraversalPreview, DriveError, FixtureObserver, RunEnd, drive, open_session,
};
use crate::error::FixtureError;
use crate::fixture::RuntimeFixture;
use crate::prompt::PromptCardinality;

/// Runs one fixture for a coverage report. A run that fails or reaches `step_limit` still reports
/// what it reached; only a scene that cannot start is an error.
pub fn observe_coverage(
    asset: &CompiledDialogue,
    block: &str,
    fixture: &RuntimeFixture,
    identity: FixtureIdentity,
    locale: Option<DialogueTraversalPreview<'_>>,
    step_limit: usize,
) -> Result<FixtureRun, FixtureError> {
    let mut session = open_session(asset, block, locale)?;
    let prompts = PromptCardinality::new(asset);
    let mut observer = CoverageObserver {
        observations: Vec::new(),
        steps: 0,
        limit: step_limit,
    };
    let outcome = match drive(
        &mut session,
        fixture,
        fixture.inputs(locale),
        &prompts,
        &mut observer,
    ) {
        Ok(RunEnd::Ended) => RunOutcome::Completed,
        Ok(RunEnd::Stopped(())) => RunOutcome::StoppedAtLimit { limit: step_limit },
        Err(DriveError::Fixture(error)) => RunOutcome::Failed(run_failure(error)),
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

fn run_failure(error: FixtureError) -> RunFailure {
    match error {
        FixtureError::MissingCondition { query, .. } => RunFailure::MissingCondition { query },
        FixtureError::ConditionValuesUsedUp { query, listed } => {
            RunFailure::ConditionValuesUsedUp { query, listed }
        }
        FixtureError::Reply(failure) => RunFailure::Reply(*failure),
        FixtureError::MissingChoice { prompt_keys } => RunFailure::MissingChoice { prompt_keys },
        FixtureError::ChoicesUsedUp { key, listed } => RunFailure::ChoicesUsedUp { key, listed },
        FixtureError::UnacknowledgedEffect { effect } => {
            RunFailure::UnacknowledgedEffect { effect }
        }
        error => RunFailure::Error {
            message: error.to_string(),
        },
    }
}

struct CoverageObserver {
    observations: Vec<Observation>,
    steps: usize,
    limit: usize,
}

impl FixtureObserver for CoverageObserver {
    type Stop = ();
    type Error = !;

    fn event(&mut self, event: &PreviewEvent, _trace: &PreviewTrace) -> Result<(), !> {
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

    fn operation(&mut self, _session: &DialogueSession) -> Result<ControlFlow<()>, !> {
        self.steps += 1;
        Ok(if self.steps >= self.limit {
            ControlFlow::Break(())
        } else {
            ControlFlow::Continue(())
        })
    }
}
