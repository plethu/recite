//! Folding, document outline and workspace symbol requests.

use lsp_types::{FoldingRange, Uri, WorkspaceSymbol};
use recite_compiler::authoring::CancellationToken;

use super::LspWorkspace;
use crate::features::{self, OutlineSymbol};

impl LspWorkspace {
    /// The open document's foldable blocks, branches and long lines and choices.
    pub(crate) fn folding_ranges(&self, uri: &Uri) -> Option<Vec<FoldingRange>> {
        Some(features::folding_ranges(
            self.documents.document(uri)?.text(),
        ))
    }

    /// The open document's blocks, with their lines and choices beneath.
    pub(crate) fn document_symbols(&self, uri: &Uri) -> Option<Vec<OutlineSymbol>> {
        Some(features::document_symbols(
            self.documents.document(uri)?.text(),
            self.encoding,
        ))
    }

    /// Blocks and stable IDs matching `query` in every project the server has open.
    pub(crate) fn workspace_symbols_with_control(
        &self,
        query: &str,
        control: &CancellationToken,
    ) -> Option<Vec<WorkspaceSymbol>> {
        let mut symbols = Vec::new();
        for (id, partition) in &self.partitions {
            control.checkpoint().ok()?;
            symbols.extend(features::workspace_symbols(
                query,
                &partition.kernel.snapshot().query(control),
                |key| self.uri_for_document_key(id, key),
                self.encoding,
            ));
        }
        Some(symbols)
    }
}
