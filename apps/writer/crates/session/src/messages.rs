//! UI wording uses the canonical Fluent catalogue, separate from dialogue PO.
use recite_ui::UiCatalog;
pub use recite_ui::{MsgId, UiArg};
thread_local! {
    static MESSAGES: Result<UiCatalog, recite_ui::CatalogError> = UiCatalog::load_default();
}
pub fn text(id: MsgId) -> String {
    MESSAGES.with(|catalogue| match catalogue {
        Ok(catalogue) => catalogue.text(id),
        Err(error) => format!("[UI text unavailable: {error}]"),
    })
}
/// Wording with named arguments, such as a suggested replacement or a line number.
pub fn format<const N: usize, V: Into<recite_ui::UiArg>>(
    id: MsgId,
    arguments: [(&str, V); N],
) -> String {
    MESSAGES.with(|catalogue| match catalogue {
        Ok(catalogue) => catalogue.format_pairs(id, arguments),
        Err(error) => format!("[UI text unavailable: {error}]"),
    })
}
pub fn diagnostic(diagnostic: &recite_core::Diagnostic) -> String {
    rendered(diagnostic).map_or_else(|| diagnostic.message.clone(), |shown| shown.primary_text)
}

/// How to fix what a diagnostic reports, for those that say.
pub fn diagnostic_help(diagnostic: &recite_core::Diagnostic) -> Option<String> {
    rendered(diagnostic).map_or_else(|| diagnostic.help.clone(), |shown| shown.help)
}

fn rendered(diagnostic: &recite_core::Diagnostic) -> Option<recite_ui::RenderedDiagnostic> {
    MESSAGES.with(|catalogue| {
        let record = diagnostic.record().ok()?;
        catalogue.as_ref().ok()?.render_diagnostic(&record).ok()
    })
}
