//! Semantic tokens and inlay hints for an open source document.

use lsp_types::{InlayHint, Range, SemanticTokens, Uri};
use recite_compiler::authoring::CancellationToken;

use super::LspWorkspace;
use crate::features;

impl LspWorkspace {
    pub(crate) fn semantic_tokens_with_control(
        &self,
        uri: &Uri,
        control: &CancellationToken,
    ) -> Option<SemanticTokens> {
        control.checkpoint().ok()?;
        self.documents.document(uri)?;
        let (partition, key) = self.source_document(uri)?;
        let query = self.partition(&partition)?.kernel.snapshot().query(control);
        features::semantic_tokens(&query, &key, self.encoding)
    }

    pub(crate) fn inlay_hints_with_control(
        &self,
        uri: &Uri,
        range: Range,
        control: &CancellationToken,
    ) -> Option<Vec<InlayHint>> {
        control.checkpoint().ok()?;
        self.documents.document(uri)?;
        if let Some(fixture) = self.open_fixture(uri) {
            return self.fixture_inlay_hints(&fixture, range, control);
        }
        let (partition, key) = self.source_document(uri)?;
        let query = self.partition(&partition)?.kernel.snapshot().query(control);
        features::inlay_hints(&query, &key, range, &self.ui_catalog, self.encoding)
    }
}
