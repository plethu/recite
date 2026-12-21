use std::sync::Arc;

use lsp_types::Uri;
use recite_core::Diagnostic;

use super::{DiagnosticRefresh, DocumentDiagnostics, LspWorkspace};
use crate::paths::{file_path_to_uri, uri_to_file_path};

mod merge;

impl LspWorkspace {
    /// Findings on the source file at `uri`.
    pub(super) fn save_impact_diagnostics(&self, uri: &Uri) -> impl Iterator<Item = &Diagnostic> {
        // Most workspaces have no findings; skip resolving the path for them.
        let path = (!self.save_impact.is_empty())
            .then(|| uri_to_file_path(uri).and_then(|path| std::fs::canonicalize(path).ok()))
            .flatten();
        self.save_impact
            .values()
            .filter_map(move |impact| impact.sources.get(path.as_ref()?))
            .flatten()
            .map(|finding| &finding.diagnostic)
    }

    /// Manifests with removed-block findings, merged with any discovery
    /// diagnostics of the same manifest.
    pub(super) fn save_impact_manifests(&self) -> impl Iterator<Item = DiagnosticRefresh> + '_ {
        self.save_impact
            .values()
            .filter_map(|impact| impact.manifest.as_ref())
            .filter_map(|manifest| {
                let mut diagnostics = self
                    .saved
                    .manifest_diagnostics()
                    .get(&manifest.path)
                    .map(|entry| entry.diagnostics.clone())
                    .unwrap_or_default();
                diagnostics.extend(manifest.diagnostics.iter().cloned());
                Some(DiagnosticRefresh::Publish(DocumentDiagnostics {
                    uri: file_path_to_uri(&manifest.path)?,
                    text: Arc::clone(&manifest.text),
                    version: None,
                    diagnostics,
                    generation: self.generation,
                }))
            })
    }
}
