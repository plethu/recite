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
/// A finding in the words the command line and editors use for it.
pub fn diagnostic(diagnostic: &recite_core::Diagnostic) -> String {
    MESSAGES
        .with(|catalogue| {
            let record = diagnostic.record().ok()?;
            Some(
                catalogue
                    .as_ref()
                    .ok()?
                    .render_diagnostic(&record)
                    .ok()?
                    .primary_text,
            )
        })
        .unwrap_or_else(|| diagnostic.message.clone())
}
