use std::fs;
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;

use lsp_types::{TextDocumentContentChangeEvent, Uri};

use super::project_index::{PathScope, ProjectIdentity, STANDALONE_PARTITION, SavedProjectIndex};
use super::{DiagnosticRefresh, LspWorkspace, WorkspaceChangeResult};
use crate::documents::{DocumentChangeResult, OpenDocumentStore};
use crate::paths::uri_to_file_path;
use crate::summary::OpenFileIdentity;

impl LspWorkspace {
    pub(crate) fn open_refreshes(
        &mut self,
        uri: &Uri,
        version: i32,
        text: String,
    ) -> Vec<DiagnosticRefresh> {
        if self.documents.document(uri).is_some() {
            return Vec::new();
        }
        let previous_authority = self.schema_authority_for_uri(uri);
        let identity = self.open_identity(uri.clone());
        let mut documents = self.documents.clone();
        documents.open(identity, version, text);
        if self
            .rebuild_for_documents(Arc::clone(&self.saved), documents)
            .is_err()
        {
            return Vec::new();
        }
        if let Some(document) = self.documents.document(uri)
            && !self.is_schema_document_uri(uri)
        {
            return vec![self.publish_open_document(document)];
        }
        match self.schema_refresh_for_uri(uri) {
            super::SchemaRefreshOutcome::NotSchema => self
                .documents
                .document(uri)
                .map(|document| vec![self.publish_open_document(document)])
                .unwrap_or_default(),
            outcome => self.schema_transition(previous_authority, outcome),
        }
    }

    pub(crate) fn change(
        &mut self,
        uri: &Uri,
        version: i32,
        changes: Vec<TextDocumentContentChangeEvent>,
    ) -> WorkspaceChangeResult {
        let previous_authority = self.schema_authority_for_uri(uri);
        let identity = self.open_identity(uri.clone());
        let mut documents = self.documents.clone();
        match documents.change(identity, version, changes) {
            DocumentChangeResult::Accepted(_) => {
                if self
                    .rebuild_for_documents(Arc::clone(&self.saved), documents)
                    .is_err()
                {
                    return WorkspaceChangeResult::Rejected;
                }
                if self.is_schema_document_uri(uri) {
                    match self.schema_refresh_for_uri(uri) {
                        super::SchemaRefreshOutcome::Silent => {
                            return WorkspaceChangeResult::AcceptedRefreshes(Vec::new());
                        }
                        super::SchemaRefreshOutcome::NotSchema => {
                            let Some(document) = self.documents.document(uri) else {
                                return WorkspaceChangeResult::Rejected;
                            };
                            return WorkspaceChangeResult::Accepted(
                                self.publish_open_document(document),
                            );
                        }
                        outcome => {
                            let refreshes = self.schema_transition(previous_authority, outcome);
                            return WorkspaceChangeResult::AcceptedRefreshes(refreshes);
                        }
                    }
                }
                let Some(document) = self.documents.document(uri) else {
                    return WorkspaceChangeResult::Rejected;
                };
                WorkspaceChangeResult::Accepted(self.publish_open_document(document))
            }
            DocumentChangeResult::Stale => WorkspaceChangeResult::Stale,
            DocumentChangeResult::Malformed => WorkspaceChangeResult::Malformed,
            DocumentChangeResult::Unopened => WorkspaceChangeResult::Unopened,
        }
    }

    pub(super) fn refresh_open_identities(
        &self,
        saved: &SavedProjectIndex,
        documents: &mut OpenDocumentStore,
    ) -> bool {
        let uris = documents
            .documents()
            .map(|document| document.identity().uri.clone())
            .collect::<Vec<_>>();
        let mut changed = false;
        for uri in uris {
            changed |= documents
                .refresh_identity(&self.open_identity_for(saved, uri))
                .is_some_and(|refresh| refresh.identity_changed);
        }
        changed
    }

    fn open_identity(&self, uri: Uri) -> OpenFileIdentity {
        self.open_identity_for(&self.saved, uri)
    }

    fn open_identity_for(&self, saved: &SavedProjectIndex, uri: Uri) -> OpenFileIdentity {
        let Some(path) = uri_to_file_path(&uri) else {
            return uri_keyed_open_identity(uri);
        };
        let (canonical_path, _path_exists) = canonical_or_normalized_path(&path);
        // The existing-parent canonical path is a stable identity for a
        // missing buffer too. Resolve its project key regardless of whether
        // the final path exists so opening a draft and saving it later cannot
        // reseed the document as a standalone `~lsp` key.
        let (partition, project_relative_path) =
            match saved.project_identity_for_open_path(&canonical_path) {
                Some(ProjectIdentity { partition, key }) => (partition, Some(key)),
                None => (saved.fixture_partition(&canonical_path), None),
            };
        let scope = match saved.path_scope(&canonical_path) {
            PathScope::Project(_) => crate::summary::OpenFileScope::Project,
            PathScope::Excluded => crate::summary::OpenFileScope::Excluded,
            PathScope::Standalone => crate::summary::OpenFileScope::Standalone,
        };

        OpenFileIdentity {
            uri,
            saved_path: Some(canonical_path),
            project_relative_path,
            partition,
            scope,
        }
    }
}

fn canonical_or_normalized_path(path: &Path) -> (PathBuf, bool) {
    if let Ok(canonical_path) = fs::canonicalize(path) {
        return (canonical_path, true);
    }

    let normalized = lexically_normalized_path(path);
    let mut missing_components = Vec::new();
    let mut cursor = normalized.as_path();
    loop {
        if let Ok(canonical_parent) = fs::canonicalize(cursor) {
            let mut path = canonical_parent;
            for component in missing_components.iter().rev() {
                path.push(component);
            }
            return (path, false);
        }

        let Some(component) = cursor.file_name() else {
            return (normalized, false);
        };
        missing_components.push(component.to_owned());
        let Some(parent) = cursor.parent() else {
            return (normalized, false);
        };
        cursor = parent;
    }
}

fn lexically_normalized_path(path: &Path) -> PathBuf {
    let mut normalized = PathBuf::new();
    for component in path.components() {
        match component {
            Component::Prefix(prefix) => normalized.push(prefix.as_os_str()),
            Component::RootDir => normalized.push(Path::new(std::path::MAIN_SEPARATOR_STR)),
            Component::CurDir => {}
            Component::ParentDir => {
                normalized.pop();
            }
            Component::Normal(component) => normalized.push(component),
        }
    }
    normalized
}

fn uri_keyed_open_identity(uri: Uri) -> OpenFileIdentity {
    OpenFileIdentity {
        uri,
        saved_path: None,
        project_relative_path: None,
        partition: STANDALONE_PARTITION.to_owned(),
        scope: crate::summary::OpenFileScope::Standalone,
    }
}
