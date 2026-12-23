use std::ops::ControlFlow;

use recite_core::ChoiceId;
use recite_core::compiled::CompiledDialogue;
use recite_runtime::DialogueSession;
use recite_runtime::preview::{PreviewEvent, PreviewTrace};

use crate::answers::Answers;
use crate::drive::{
    DialogueTraversalPreview, DriveError, FixtureObserver, RunEnd, drive_with, open_session,
};
use crate::error::FixtureError;
use crate::fixture::RuntimeFixture;
use crate::prompt::PromptCardinality;

#[derive(Debug, Eq, PartialEq)]
pub struct PlayedReplies {
    pub played: Vec<ChoiceId>,
    pub unused: Vec<String>,
}

/// The replies a run gives in play order, or none when it is still going after `step_limit`.
pub fn played_replies(
    asset: &CompiledDialogue,
    block: &str,
    fixture: &RuntimeFixture,
    locale: Option<DialogueTraversalPreview<'_>>,
    step_limit: usize,
) -> Result<Option<PlayedReplies>, FixtureError> {
    let mut session = open_session(asset, block, locale)?;
    let mut answers = Answers::new(fixture);
    let mut observer = ReplyObserver {
        played: Vec::new(),
        steps_remaining: step_limit,
    };
    match drive_with(
        &mut session,
        &mut answers,
        fixture.inputs(locale),
        &PromptCardinality::new(asset),
        &mut observer,
    ) {
        Ok(RunEnd::Ended) => Ok(Some(PlayedReplies {
            played: observer.played,
            unused: answers.unused_replies(),
        })),
        Ok(RunEnd::Stopped(())) => Ok(None),
        Err(DriveError::Fixture(error)) => Err(error),
    }
}

struct ReplyObserver {
    played: Vec<ChoiceId>,
    steps_remaining: usize,
}

impl FixtureObserver for ReplyObserver {
    type Stop = ();
    type Error = !;

    fn event(&mut self, event: &PreviewEvent, _trace: &PreviewTrace) -> Result<(), !> {
        if let PreviewEvent::ChoiceSelected { choice_id, .. } = event {
            self.played.push(choice_id.clone());
        }
        Ok(())
    }

    fn operation(&mut self, _session: &DialogueSession) -> Result<ControlFlow<()>, !> {
        self.steps_remaining = self.steps_remaining.saturating_sub(1);
        Ok(if self.steps_remaining == 0 {
            ControlFlow::Break(())
        } else {
            ControlFlow::Continue(())
        })
    }
}
