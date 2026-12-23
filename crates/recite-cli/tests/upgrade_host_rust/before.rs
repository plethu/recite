//! A game's console preview. Réponses: a `ConditionAnswer` for each request.

#[rustfmt::skip]
use recite_runtime::{
    ConditionValue,
    preview::{
        ConditionAnswer, PreviewCommand, PreviewConditionRequestId, PreviewConditionResult,
        PreviewInputs, PreviewOutput, PreviewSession,
    },
};

/// What the console asked for last.
pub(super) enum Asked {
    ConditionAnswer(ConditionAnswer),
    Nothing,
}

pub(super) struct Oracle(pub(super) bool);

impl Oracle {
    pub(super) fn answer(&self) -> ConditionAnswer {
        ConditionAnswer::Value(ConditionValue::Bool(self.0))
    }
}

pub(super) fn command(request_id: PreviewConditionRequestId, oracle: &Oracle) -> PreviewCommand {
    let answer = oracle.answer();
    PreviewCommand::Answer {
        request_id,
        answer,
    }
}

pub(super) fn refusal(request_id: PreviewConditionRequestId) -> PreviewCommand {
    PreviewCommand::Answer {
        request_id,
        answer: ConditionAnswer::Failed {
            reason: "no answer: the player left".to_owned(),
        },
    }
}

pub(super) fn is_refusal(command: &PreviewCommand) -> bool {
    matches!(
        command,
        PreviewCommand::Answer {
            answer: ConditionAnswer::Failed { .. },
            ..
        }
    )
}

pub(super) fn said(command: &PreviewCommand) -> Asked {
    match command {
        PreviewCommand::Answer { answer, .. } => Asked::ConditionAnswer(answer.clone()),
        _ => Asked::Nothing,
    }
}

pub(super) fn first_and_last(answers: &[ConditionAnswer]) -> [PreviewConditionResult; 2] {
    let unanswered = PreviewConditionResult::Failed {
        reason: "nothing asked".to_owned(),
    };
    let last = answers.last().map_or(unanswered, PreviewConditionResult::from_answer);
    [PreviewConditionResult::from(&answers[0]), last]
}

pub(super) fn reply(
    session: &mut PreviewSession<'_>,
    request: PreviewConditionRequestId,
    oracle: &Oracle,
) -> PreviewOutput {
    session.answer(request, oracle.answer(), PreviewInputs::new())
}
