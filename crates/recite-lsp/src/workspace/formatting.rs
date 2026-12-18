//! Document formatting requests.

use lsp_types::{TextEdit, Uri};
use recite_ui::MsgId;

use super::LspWorkspace;
use crate::features;

impl LspWorkspace {
    /// Edits that put the open document in the canonical layout, `None` when it isn't open, or
    /// the message to show when the formatter refuses its own output.
    pub(crate) fn formatting(&self, uri: &Uri) -> Result<Option<Vec<TextEdit>>, String> {
        let Some(document) = self.documents.document(uri) else {
            return Ok(None);
        };
        features::formatting(uri.as_str(), document.text(), self.encoding)
            .map(Some)
            .map_err(|features::FormatterRefused| self.ui_catalog.text(MsgId::LspFormatUnsafe))
    }
}
