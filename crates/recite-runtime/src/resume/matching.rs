//! Compare statement keys in a patched asset with a saved resume anchor.

use crate::anchor::{Landmark, Signature};
use crate::session_snapshot::{
    DialogueEffectModeSnapshot, DialogueLandmarkSnapshot, DialogueStatementSignatureSnapshot,
};

/// Whether this statement is the saved landmark. A prompt matches when it
/// keeps its saved prompt line or any saved choice, so adding, removing or
/// rewording choices still finds it.
pub(super) fn landmark_matches(
    landmark: Landmark<'_>,
    saved: &DialogueLandmarkSnapshot,
) -> Result<bool, crate::DialogueError> {
    match (landmark, saved) {
        (Landmark::Line { id }, DialogueLandmarkSnapshot::Line { id: saved }) => Ok(id == saved),
        (
            Landmark::Prompt { line, choices },
            DialogueLandmarkSnapshot::Prompt {
                line: saved_line,
                choices: saved_choices,
            },
        ) => {
            if matches!((line, saved_line.as_deref()), (Some(line), Some(saved)) if line == saved) {
                return Ok(true);
            }
            for choice in choices.iter() {
                let choice = choice?;
                if saved_choices.iter().any(|saved| saved == choice.id) {
                    return Ok(true);
                }
            }
            Ok(false)
        }
        _ => Ok(false),
    }
}

/// Whether this is the saved landmark's line, turned from a line into a
/// prompt or from a prompt into a line.
pub(super) fn landmark_changed_kind(
    landmark: Landmark<'_>,
    saved: &DialogueLandmarkSnapshot,
) -> bool {
    match (landmark, saved) {
        (
            Landmark::Line { id },
            DialogueLandmarkSnapshot::Prompt {
                line: Some(saved), ..
            },
        )
        | (Landmark::Prompt { line: Some(id), .. }, DialogueLandmarkSnapshot::Line { id: saved }) => {
            id == saved
        }
        _ => false,
    }
}

pub(super) fn signature_matches(
    signature: &Signature<'_>,
    saved: &DialogueStatementSignatureSnapshot,
) -> bool {
    match (signature, saved) {
        (
            Signature::Divert { target },
            DialogueStatementSignatureSnapshot::Divert { target: saved },
        ) => *target == saved.as_deref(),
        (Signature::End, DialogueStatementSignatureSnapshot::End) => true,
        (
            Signature::If { condition },
            DialogueStatementSignatureSnapshot::If { condition: saved },
        ) => condition.as_bytes().as_slice() == saved.as_slice(),
        (
            Signature::Match { scrutinee },
            DialogueStatementSignatureSnapshot::Match { scrutinee: saved },
        ) => scrutinee.as_bytes().as_slice() == saved.as_slice(),
        (
            Signature::Effect {
                mode,
                function,
                arguments,
            },
            DialogueStatementSignatureSnapshot::Effect {
                mode: saved_mode,
                function: saved_function,
                arguments: saved_arguments,
            },
        ) => {
            DialogueEffectModeSnapshot::from(*mode) == *saved_mode
                && function == saved_function
                && arguments.as_bytes().as_slice() == saved_arguments.as_slice()
        }
        _ => false,
    }
}
