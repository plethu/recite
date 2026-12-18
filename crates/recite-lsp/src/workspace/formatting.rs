//! Document formatting requests.

use lsp_types::{TextEdit, Uri};
use recite_core::Indent;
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
        let indent = self
            .partition_id_for_open(document)
            .map_or_else(Indent::default, |partition| {
                self.indent_for_partition(&partition)
            });
        features::formatting(uri.as_str(), document.text(), indent, self.encoding)
            .map(Some)
            .map_err(|features::FormatterRefused| self.ui_catalog.text(MsgId::LspFormatUnsafe))
    }

    /// The indentation a partition's project asks for, or the default for loose files.
    pub(super) fn indent_for_partition(&self, partition: &str) -> Indent {
        self.saved
            .manifest_for_partition(partition)
            .map_or_else(Indent::default, |manifest| {
                manifest.source().manifest().format.indent
            })
    }
}
