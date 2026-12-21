//! Findings arriving from the stdio server's save-impact worker.
use std::path::{Path, PathBuf};
use std::sync::Arc;

use lsp_types::Uri;

use super::super::LspWorkspace;
use crate::paths::file_path_to_uri;
use recite_build::save_impact::{ImpactBatch, ProjectImpact};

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
