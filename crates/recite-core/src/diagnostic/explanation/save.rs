use super::DiagnosticExplanation;
use crate::DiagnosticCategory;

pub(super) const EXPLANATIONS: &[DiagnosticExplanation] = &[DiagnosticExplanation::new(
    "RECITE_SAVE001",
    DiagnosticCategory::Save,
    "Players who saved here in the project's `[saves] baseline` release cannot resume where they were after this change; the game's fallback decides where they continue.",
    &[
        "A statement between the block's last stable ID and the save point was added, removed or edited.",
        "The stable ID a save point is located by was removed, moved to another block or duplicated.",
        "The block was removed or renamed.",
    ],
    &[
        "Keep the edit if the fallback is intended, and acknowledge the block with `recite save impact --check --allow-fallback BLOCK` in CI.",
        "Otherwise restore the statement or stable ID, or add a stable ID next to the save point so saves can relocate.",
    ],
)];
