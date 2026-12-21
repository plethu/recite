//! Findings in a writer's words, where the command line and editors speak of blocks and save points.
use recite_core::{Diagnostic, DiagnosticArgumentValue};
use recite_writer_session::localisation::setup::languages;
use recite_writer_session::messages::{self, MsgId, UiArg, format};

const SAVE_CAUSES: &str = "diagnostic-save-001-";

/// What players who saved in `beat` in `release` lose, and why.
pub(super) fn saves(beat: &str, release: &str, diagnostic: &Diagnostic) -> String {
    let cause = diagnostic
        .presentation
        .as_ref()
        .and_then(|presentation| presentation.id().as_str().strip_prefix(SAVE_CAUSES))
        .unwrap_or("other");
    format(
        MsgId::WriterFindingSaves,
        [("beat", beat), ("release", release), ("cause", cause)],
    )
}

/// How much of `beat` some catalogues lack, naming their languages.
pub(super) fn translation(beat: &str, diagnostic: &Diagnostic) -> String {
    let arguments = diagnostic
        .presentation
        .as_ref()
        .map(|presentation| presentation.arguments());
    let argument = |name: &str| arguments.and_then(|arguments| arguments.get(name));
    let (
        Some(DiagnosticArgumentValue::Integer(count)),
        Some(DiagnosticArgumentValue::String(tags)),
    ) = (argument("count"), argument("languages"))
    else {
        return messages::diagnostic(diagnostic);
    };
    let languages = tags
        .split(", ")
        .map(|tag| languages::name(tag).unwrap_or_else(|| tag.to_owned()))
        .collect::<Vec<_>>()
        .join(", ");
    format(
        MsgId::WriterFindingTranslation,
        [
            ("beat", UiArg::from(beat)),
            ("count", UiArg::from(*count)),
            ("languages", UiArg::from(languages)),
        ],
    )
}

/// The beat a finding with nothing left to mark is about.
pub(super) fn block(diagnostic: &Diagnostic) -> Option<&str> {
    match diagnostic.presentation.as_ref()?.arguments().get("block")? {
        DiagnosticArgumentValue::String(block) => Some(block),
        _ => None,
    }
}
