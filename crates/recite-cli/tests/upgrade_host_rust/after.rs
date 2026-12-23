//! A game's console preview. Réponses: a `ConditionAnswer` for each request.

#[rustfmt::skip]
use recite_runtime::{
    ConditionValue,
    preview::{
        PreviewCommand, PreviewConditionRequestId, PreviewConditionResult,
        PreviewInputs, PreviewOutput, PreviewSession,
    },
};

/// What the console asked for last.
pub(super) enum Asked {
    ConditionAnswer(PreviewConditionResult),
    Nothing,
}

pub(super) struct Oracle(pub(super) bool);

impl Oracle {
    pub(super) fn answer(&self) -> PreviewConditionResult {
        PreviewConditionResult::Value(ConditionValue::Bool(self.0))
    }
}

pub(super) fn command(request_id: PreviewConditionRequestId, oracle: &Oracle) -> PreviewCommand {
    let answer = oracle.answer();
    PreviewCommand::Resolve {
        request_id,
        result: answer,
    }
}

pub(super) fn refusal(request_id: PreviewConditionRequestId) -> PreviewCommand {
    PreviewCommand::Resolve {
        request_id,
        result: PreviewConditionResult::Failed {
            reason: "no answer: the player left".to_owned(),
        },
    }
}

pub(super) fn is_refusal(command: &PreviewCommand) -> bool {
    matches!(
        command,
        PreviewCommand::Resolve {
            result: PreviewConditionResult::Failed { .. },
            ..
        }
    )
}

pub(super) fn said(command: &PreviewCommand) -> Asked {
    match command {
        PreviewCommand::Resolve { result: answer, .. } => Asked::ConditionAnswer(answer.clone()),
        _ => Asked::Nothing,
    }
}

pub(super) fn first_and_last(answers: &[PreviewConditionResult]) -> [PreviewConditionResult; 2] {
    let unanswered = PreviewConditionResult::Failed {
        reason: "nothing asked".to_owned(),
    };
    let last = answers.last().map_or(unanswered, Clone::clone);
    [answers[0].clone(), last]
}

pub(super) fn reply(
    session: &mut PreviewSession<'_>,
    request: PreviewConditionRequestId,
    oracle: &Oracle,
) -> PreviewOutput {
    session.resolve(request, oracle.answer(), PreviewInputs::new())
}
