//! Document formatting requests.

use lsp_types::{TextEdit, Uri};

use super::LspWorkspace;
use crate::features;

impl LspWorkspace {
    /// Edits that put the open document in the canonical layout, or `None` when it isn't open.
    pub(crate) fn formatting(&self, uri: &Uri) -> Option<Vec<TextEdit>> {
        let document = self.documents.document(uri)?;
        Some(features::formatting(
            uri.as_str(),
            document.text(),
            self.encoding,
        ))
    }
}
