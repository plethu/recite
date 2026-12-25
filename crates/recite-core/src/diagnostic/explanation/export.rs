use super::DiagnosticExplanation;
use crate::DiagnosticCategory;

pub(super) const EXPLANATIONS: &[DiagnosticExplanation] = &[
    DiagnosticExplanation::new(
        "RECITE_EXPORT001",
        DiagnosticCategory::Export,
        "Something in the dialogue works differently in the exported project.",
        &["The other tool has something similar, but not the same."],
        &["Check how it plays in the exported project."],
    ),
    DiagnosticExplanation::new(
        "RECITE_EXPORT002",
        DiagnosticCategory::Export,
        "Something in the dialogue isn't in the exported project.",
        &["The other tool has nowhere to put it."],
        &["If your game needs it, add it to the exported project."],
    ),
];
