//! Document formatting requests, and the indentation they and quick fixes write.

use lsp_types::{TextEdit, Uri};
use recite_core::Indent;
use recite_ui::MsgId;

use super::LspWorkspace;
use crate::features;
use crate::paths::uri_to_file_path;

impl LspWorkspace {
    /// Edits that put the open document in the canonical layout, `None` when it isn't open, or
    /// the message to show when the layout can't be decided or the formatter refuses its output.
    pub(crate) fn formatting(&self, uri: &Uri) -> Result<Option<Vec<TextEdit>>, String> {
        let Some(document) = self.documents.document(uri) else {
            return Ok(None);
        };
        let indent = project_indent(uri)
            .ok_or_else(|| self.ui_catalog.text(MsgId::LspFormatManifestUnreadable))?;
        features::formatting(uri.as_str(), document.text(), indent, self.encoding)
            .map(Some)
            .map_err(|features::FormatterRefused| self.ui_catalog.text(MsgId::LspFormatUnsafe))
    }
}

/// The indentation the project around `uri` asks for, as `recite fmt` reads it: the defaults
/// outside a project, and `None` when the project's manifest can't be read.
pub(super) fn project_indent(uri: &Uri) -> Option<Indent> {
    let Some(path) = uri_to_file_path(uri) else {
        return Some(Indent::default());
    };
    let directory = path.parent().unwrap_or(&path);
    recite_config::project_format(directory)
        .ok()
        .map(|format| format.indent)
}
