use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use lsp_types::Uri;

use super::WorkspaceConfig;
use super::config::{WorkspaceDiscovery, WorkspaceDiscoveryState};
use crate::paths::{file_path_to_uri, uri_to_file_path};
use crate::summary::SavedFileIdentity;
use recite_config::{DiscoveredDocument, Incomplete};

#[path = "affected_files.rs"]
mod affected_files;
#[path = "project_diagnostics.rs"]
pub(super) mod project_diagnostics;
#[path = "project_identity.rs"]
mod project_identity;
#[path = "project_manifest.rs"]
mod project_manifest;
#[path = "saved_uris.rs"]
mod saved_uris;

use project_diagnostics::ManifestDiagnostics;
pub(super) use project_identity::{PathScope, ProjectIdentity};
use saved_uris::SavedUris;

/// The partition of open files that belong to no project.
pub(crate) const STANDALONE_PARTITION: &str = "standalone";

pub(super) struct SavedProjectIndex {
    workspace_root: PathBuf,
    lexical_roots: Vec<PathBuf>,
    fallback_roots: Vec<PathBuf>,
    roots: Vec<PathBuf>,
    pub(super) documents: BTreeMap<PathBuf, SavedDocument>,
    /// The project-relative paths of `documents`.
    keys: BTreeSet<String>,
    discoveries: Vec<WorkspaceDiscovery>,
    /// Where each manifest's text is, which a linked manifest doesn't say in its name.
    manifest_files: BTreeSet<PathBuf>,
    manifest_diagnostics: BTreeMap<PathBuf, ManifestDiagnostics>,
    partition_completeness: BTreeMap<String, bool>,
    uris: SavedUris,
    #[cfg(any(test, feature = "bench-support"))]
    rereads: usize,
}

impl SavedProjectIndex {
    pub(super) fn discover(config: &WorkspaceConfig) -> Self {
        Self::from_discoveries(
            config.lexical_roots.clone(),
            config.fallback_roots.clone(),
            config.discoveries.clone(),
        )
    }

    pub(super) fn from_discoveries(
        lexical_roots: Vec<PathBuf>,
        fallback_roots: Vec<PathBuf>,
        discoveries: Vec<WorkspaceDiscovery>,
    ) -> Self {
        let mut index = Self {
            workspace_root: common_project_root(&fallback_roots),
            lexical_roots,
            roots: roots_for_discoveries(&fallback_roots, &discoveries),
            fallback_roots,
            documents: BTreeMap::new(),
            keys: BTreeSet::new(),
            manifest_files: discoveries
                .iter()
                .filter_map(WorkspaceDiscovery::manifest_path)
                .filter_map(|path| fs::canonicalize(path).ok())
                .collect(),
            discoveries,
            manifest_diagnostics: BTreeMap::new(),
            partition_completeness: BTreeMap::new(),
            uris: SavedUris::default(),
            #[cfg(any(test, feature = "bench-support"))]
            rereads: 0,
        };
        for discovery in index.discoveries.clone() {
            match discovery.state {
                WorkspaceDiscoveryState::Manifest(report) => {
                    index.add_manifest_diagnostics(&report);
                    let project_root = report.manifest().project_root();
                    index.record_coverage(project_root, report.is_complete());
                    let files = report.files().unwrap_or_else(Incomplete::into_readable);
                    for document in files.documents() {
                        index.insert_discovered(document);
                    }
                    if project_root != discovery.root {
                        index.insert_unscoped_sources(&discovery.root);
                    }
                }
                WorkspaceDiscoveryState::Manifestless => {
                    index.insert_unscoped_sources(&discovery.root);
                }
                WorkspaceDiscoveryState::Failed {
                    manifest_path,
                    text,
                    diagnostics,
                } => {
                    index.record_coverage(&discovery.root, false);
                    index.add_manifest_diagnostics_value(manifest_path, text, diagnostics);
                }
            }
        }
        index.uris = SavedUris::new(index.documents.values());
        index
    }

    /// The project as it is on disk now, read once.
    pub(super) fn reread(&self) -> Self {
        let reread = Self::from_discoveries(
            self.lexical_roots.clone(),
            self.fallback_roots.clone(),
            super::config::discover_workspace_roots(&self.fallback_roots),
        );
        #[cfg(any(test, feature = "bench-support"))]
        let reread = Self {
            rereads: self.rereads + 1,
            ..reread
        };
        reread
    }

    #[cfg(any(test, feature = "bench-support"))]
    pub(super) const fn rereads(&self) -> usize {
        self.rereads
    }

    pub(super) fn document_by_uri(&self, uri: &Uri) -> Option<&SavedDocument> {
        let path = uri_to_file_path(uri)?;
        let path = canonical_or_existing_parent_path(&path)?;
        self.documents.get(&path)
    }

    pub(super) fn discoveries(&self) -> &[WorkspaceDiscovery] {
        &self.discoveries
    }

    /// The valid manifest that owns a manifest-backed partition.
    pub(super) fn manifest_for_partition(
        &self,
        partition: &str,
    ) -> Option<&recite_config::ProjectManifest> {
        self.discoveries
            .iter()
            .find_map(|discovery| match &discovery.state {
                WorkspaceDiscoveryState::Manifest(report)
                    if crate::paths::stable_path_identity(report.manifest().project_root())
                        == partition =>
                {
                    Some(report.manifest())
                }
                _ => None,
            })
    }

    pub(super) fn any_prose_enabled(&self) -> bool {
        self.discoveries.iter().any(|discovery| {
            matches!(
                &discovery.state,
                WorkspaceDiscoveryState::Manifest(report)
                    if report.manifest().source().manifest().prose.enabled
            )
        })
    }

    pub(super) fn partition_ids(&self) -> BTreeSet<String> {
        let mut partitions = BTreeSet::new();
        for discovery in &self.discoveries {
            match &discovery.state {
                WorkspaceDiscoveryState::Manifest(report) => {
                    partitions.insert(crate::paths::stable_path_identity(
                        report.manifest().project_root(),
                    ));
                    if report.manifest().project_root() != discovery.root {
                        partitions.insert(crate::paths::stable_path_identity(&discovery.root));
                    }
                }
                WorkspaceDiscoveryState::Manifestless | WorkspaceDiscoveryState::Failed { .. } => {
                    partitions.insert(crate::paths::stable_path_identity(&discovery.root));
                }
            }
        }
        partitions.insert(STANDALONE_PARTITION.to_owned());
        partitions
    }

    /// Files outside every project have no discovery report proving that all of them were read, so
    /// their partition is never complete.
    pub(super) fn partition_is_complete(&self, partition: &str) -> bool {
        self.partition_completeness
            .get(partition)
            .copied()
            .unwrap_or(false)
    }

    fn record_coverage(&mut self, root: &Path, complete: bool) {
        self.partition_completeness
            .entry(crate::paths::stable_path_identity(root))
            .and_modify(|current| *current &= complete)
            .or_insert(complete);
    }

    fn insert_discovered(&mut self, document: &DiscoveredDocument) {
        let Some(uri) = file_path_to_uri(document.path()) else {
            return;
        };
        let Some(ProjectIdentity { partition, key }) =
            self.project_identity_for_path(document.path())
        else {
            return;
        };
        self.keys.insert(key.clone());
        let identity = SavedFileIdentity {
            uri,
            canonical_path: document.path().to_owned(),
            project_relative_path: key,
        };
        let mut source_paths = self
            .documents
            .get(document.path())
            .map(|saved| saved.source_paths.clone())
            .unwrap_or_default();
        source_paths.extend(document.source_paths().iter().cloned());
        self.documents.insert(
            document.path().to_owned(),
            SavedDocument {
                text: document.text().into(),
                identity,
                partition,
                source_paths,
            },
        );
    }

    fn insert_unscoped_sources(&mut self, root: &Path) {
        let (documents, diagnostics) = recite_config::discover_unscoped_sources(root);
        self.record_coverage(
            root,
            diagnostics
                .iter()
                .all(recite_config::DiscoveryDiagnostic::is_warning),
        );
        for document in &documents {
            self.insert_discovered(document);
        }
    }
}

#[derive(Clone, Debug)]
pub(crate) struct SavedDocument {
    pub(super) text: std::sync::Arc<str>,
    pub(super) identity: SavedFileIdentity,
    /// The project it belongs to.
    pub(super) partition: String,
    source_paths: BTreeSet<PathBuf>,
}
impl SavedDocument {
    pub(super) fn query_uris(&self) -> impl Iterator<Item = Uri> + '_ {
        std::iter::once(self.identity.uri.clone()).chain(
            self.source_paths
                .iter()
                .filter_map(|path| crate::paths::file_path_to_uri(path)),
        )
    }
}

fn common_project_root(roots: &[PathBuf]) -> PathBuf {
    let Some(first) = roots.first() else {
        return PathBuf::new();
    };
    let mut common = first.clone();
    for root in &roots[1..] {
        while !root.starts_with(&common) {
            if !common.pop() {
                return PathBuf::new();
            }
        }
    }
    common
}

pub(super) fn roots_for_discoveries(
    fallback_roots: &[PathBuf],
    discoveries: &[WorkspaceDiscovery],
) -> Vec<PathBuf> {
    let mut roots = Vec::new();
    for discovery in discoveries {
        if let WorkspaceDiscoveryState::Manifest(report) = &discovery.state {
            let manifest = report.manifest();
            for root in manifest.roots() {
                // A linked source root goes missing at the link, not where it leads.
                let declared = manifest.project_root().join(root.relative());
                for root in [root.path().to_owned(), declared] {
                    if !roots.contains(&root) {
                        roots.push(root);
                    }
                }
            }
        }
    }
    roots
        .into_iter()
        .chain(fallback_roots.iter().cloned())
        .collect()
}

pub(super) fn canonical_or_existing_parent_path(path: &Path) -> Option<PathBuf> {
    if let Ok(path) = fs::canonicalize(path) {
        return Some(path);
    }
    let parent = path.parent()?;
    let parent = fs::canonicalize(parent).ok()?;
    let file_name = path.file_name()?;
    Some(parent.join(file_name))
}

pub(super) fn canonical_event_path(path: &Path) -> Option<PathBuf> {
    let parent = path.parent()?;
    let parent = fs::canonicalize(parent).ok()?;
    Some(parent.join(path.file_name()?))
}
