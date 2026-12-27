use recite_core::{Diagnostic, DiagnosticArgumentValue};
use recite_writer_session::localisation::setup::languages;
use recite_writer_session::messages::{self, MsgId, UiArg, format};
use std::path::Path;

const SAVE_CAUSES: &str = "diagnostic-save-001-";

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

/// `root` shortens the path of a file in the project.
pub(super) fn project(root: &Path, diagnostic: &Diagnostic) -> String {
    let file = Path::new(&diagnostic.span.file);
    let file = file.trim_prefix(root).display();
    let file = ("file", file.to_string());
    let text = ("text", messages::diagnostic(diagnostic));
    match messages::diagnostic_help(diagnostic) {
        Some(help) => format(
            MsgId::WriterFindingProjectHelp,
            [file, text, ("help", help)],
        ),
        None => format(MsgId::WriterFindingProject, [file, text]),
    }
}

pub(super) fn block(diagnostic: &Diagnostic) -> Option<&str> {
    match diagnostic.presentation.as_ref()?.arguments().get("block")? {
        DiagnosticArgumentValue::String(block) => Some(block),
        _ => None,
    }
}
