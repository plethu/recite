use super::DiagnosticExplanation;
use crate::DiagnosticCategory;

pub(super) const EXPLANATIONS: &[DiagnosticExplanation] = &[DiagnosticExplanation::new(
    "RECITE_TRANSLATION001",
    DiagnosticCategory::Translation,
    "Lines or choices in this block have no translation in one of the project's catalogues, or one made from earlier wording.",
    &[
        "The line or choice is new and the catalogue has not been refreshed or translated since.",
        "Its wording changed after it was translated.",
    ],
    &["Run `recite catalog refresh`, then translate or review the entries in the catalogue."],
)];
