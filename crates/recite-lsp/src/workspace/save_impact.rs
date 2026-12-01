use std::path::{Path, PathBuf};
use std::sync::Arc;

use lsp_types::Uri;
use recite_core::Diagnostic;

use super::{DiagnosticRefresh, DocumentDiagnostics, LspWorkspace};
use crate::paths::{file_path_to_uri, uri_to_file_path};
use crate::save_impact::{ImpactBatch, ProjectImpact};

impl LspWorkspace {
    /// Replaces each analyzed project's findings, returning the URIs whose
    /// diagnostics changed.
    pub(crate) fn apply_save_impact(&mut self, batch: &ImpactBatch) -> Vec<Uri> {
        let mut changed = Vec::new();
        for impact in &batch.projects {
            let previous =
                Arc::make_mut(&mut self.save_impact).insert(impact.root.clone(), impact.clone());
            for project in previous.iter().chain([impact]) {
                changed.extend(impact_paths(project).filter_map(|path| self.uri_for_path(path)));
            }
        }
        changed.sort_by(|left, right| left.as_str().cmp(right.as_str()));
        changed.dedup();
        changed
    }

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

    fn uri_for_path(&self, path: &Path) -> Option<Uri> {
        match self.saved.documents.get(path) {
            Some(document) => Some(document.identity.uri.clone()),
            None => file_path_to_uri(path),
        }
    }
}

fn impact_paths(impact: &ProjectImpact) -> impl Iterator<Item = &PathBuf> {
    impact
        .sources
        .keys()
        .chain(impact.manifest.as_ref().map(|manifest| &manifest.path))
}
