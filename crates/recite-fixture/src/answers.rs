use recite_core::ChoiceId;
use recite_runtime::preview::{PreviewConditionRequest, PreviewConditionResult, PreviewPrompt};

use crate::condition::condition_result;
use crate::error::FixtureError;
use crate::fixture::RuntimeFixture;
use crate::prompt::PromptCardinality;
use crate::reply::RepliesLeft;
use crate::turns::Turns;

pub struct Answers<'f> {
    fixture: &'f RuntimeFixture,
    conditions: Turns,
    replies: RepliesLeft<'f>,
}

impl<'f> Answers<'f> {
    #[must_use]
    pub fn new(fixture: &'f RuntimeFixture) -> Self {
        Self {
            fixture,
            conditions: Turns::default(),
            replies: RepliesLeft::new(&fixture.replies),
        }
    }

    /// As [`new`](Self::new), but a `[choices]` value written once answers only one visit to its
    /// prompt, since repeating it could keep a play going round a loop for good.
    #[must_use]
    pub fn once_each(fixture: &'f RuntimeFixture) -> Self {
        Self {
            replies: RepliesLeft::once_each(&fixture.replies),
            ..Self::new(fixture)
        }
    }

    pub fn condition(
        &mut self,
        request: &PreviewConditionRequest,
    ) -> Result<PreviewConditionResult, FixtureError> {
        condition_result(self.fixture, request, &mut self.conditions)
    }

    /// The reply to `prompt`. A reply that doesn't fit stays next.
    pub fn reply(
        &mut self,
        prompt: &PreviewPrompt,
        prompts: &PromptCardinality<'_>,
    ) -> Result<ChoiceId, FixtureError> {
        self.replies.next(prompt, prompts)
    }

    #[must_use]
    pub fn acknowledges_blocking(&self) -> bool {
        self.fixture.effects.auto_ack_blocking
    }

    pub(crate) fn finish(&self) -> Result<(), FixtureError> {
        self.replies.finish()
    }

    #[must_use]
    pub fn unused_replies(&self) -> Vec<String> {
        self.replies.unused()
    }
}
