use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use lsp_types::Uri;
use recite_compiler::authoring::AuthoringError;

use super::config::schema_paths_for_saved;
use super::project_index::SavedProjectIndex;
use super::schema_index::SchemaIndex;
use super::{DiagnosticRefresh, LspWorkspace, SchemaRefreshOutcome};
use crate::paths::{is_recite_path, uri_to_file_path};

#[path = "project_refresh/close.rs"]
mod close;
#[path = "project_refresh/project_refresh_support.rs"]
mod project_refresh_support;
#[path = "project_refresh/retired_schema.rs"]
mod retired_schema;
#[path = "project_refresh/schema_authority.rs"]
mod schema_authority;
use project_refresh_support::{clear_old_schema, coalesce_refreshes, manifest_refreshes};
use retired_schema::update_retired_schema_state;
use schema_authority::carry_schema_authorities;

/// The changes to files on disk that can affect a project.
#[derive(Default)]
struct ChangedFiles<'a> {
    manifest: bool,
    schemas: Vec<&'a Uri>,
    /// Dialogue files, catalogues and folders.
    files: Vec<&'a Uri>,
}

impl LspWorkspace {
    pub(crate) fn save(&mut self, uri: &Uri) -> Vec<DiagnosticRefresh> {
        let mut refreshes = self.refresh_files([uri]);
        if let Some(document) = self.documents.document(uri) {
            refreshes.push(self.publish_open_document(document));
        }
        coalesce_refreshes(refreshes)
    }

    /// Bring the workspace up to date with files that changed on disk. However many changed, the
    /// project is read at most once and rebuilt at most once.
    pub(crate) fn refresh_files<'a>(
        &mut self,
        uris: impl IntoIterator<Item = &'a Uri>,
    ) -> Vec<DiagnosticRefresh> {
        let changed = self.changed_files(uris);
        let reread =
            changed.manifest || !changed.files.is_empty() || self.schema_moved(&self.saved);
        if !reread && changed.schemas.is_empty() {
            return Vec::new();
        }
        let previous = Arc::clone(&self.saved);
        let saved = if reread {
            Arc::new(previous.reread())
        } else {
            Arc::clone(&previous)
        };
        let refreshed = if changed.manifest || self.schema_moved(&saved) {
            self.refresh_project_manifest(saved)
        } else {
            self.refresh_saved(saved, &changed.schemas)
        };
        let Ok(mut refreshes) = refreshed else {
            return Vec::new();
        };
        for uri in changed.schemas {
            if let SchemaRefreshOutcome::Refreshes(mut schema) = self.schema_refresh_for_uri(uri) {
                refreshes.extend(schema.pop());
            }
        }
        for uri in changed.files {
            refreshes.extend(self.publish_file(uri));
        }
        refreshes.extend(
            previous
                .documents
                .iter()
                .filter(|(path, _)| !self.saved.documents.contains_key(*path))
                .map(|(_, document)| &document.identity.uri)
                .filter(|uri| self.documents.document(uri).is_none())
                .map(|uri| self.clear(uri)),
        );
        coalesce_refreshes(refreshes)
    }

    fn changed_files<'a>(&self, uris: impl IntoIterator<Item = &'a Uri>) -> ChangedFiles<'a> {
        let mut changed = ChangedFiles::default();
        for uri in uris {
            let path = uri_to_file_path(uri);
            if path
                .as_deref()
                .is_some_and(|path| self.saved.is_manifest_candidate(path))
            {
                changed.manifest = true;
            } else if self.schema_partition_id(uri).is_some() {
                changed.schemas.push(uri);
            } else if path.is_some_and(|path| self.saved.is_affected_by(&path)) {
                changed.files.push(uri);
            }
        }
        changed
    }

    /// Whether a project's schema is somewhere else than when it was loaded: one that was missing
    /// or refused can now be read, or one that was loaded now leads outside the project.
    fn schema_moved(&self, saved: &SavedProjectIndex) -> bool {
        schema_paths_for_saved(saved, self.schema_override_path.as_ref()) != self.schema_paths
    }

    fn refresh_saved(
        &mut self,
        saved: Arc<SavedProjectIndex>,
        changed_schemas: &[&Uri],
    ) -> Result<Vec<DiagnosticRefresh>, AuthoringError> {
        let previous = Arc::clone(&self.saved);
        let mut documents = self.documents.clone();
        self.refresh_open_identities(&saved, &mut documents);
        let mut schemas = self.partition_schemas();
        for schema in schemas.values_mut() {
            if changed_schemas.iter().any(|uri| schema.matches_uri(uri)) {
                *schema = schema.base();
            }
        }
        self.rebuild_for_documents_with_schemas(saved, documents, &schemas)?;
        Ok(manifest_refreshes(self, previous.manifest_diagnostics()))
    }

    /// The diagnostics of the dialogue file at `uri`, or `None` for a folder or another file.
    fn publish_file(&self, uri: &Uri) -> Option<DiagnosticRefresh> {
        let open = self.documents.document(uri).and_then(|document| {
            let key = super::document_key_for_open(document)?;
            Some((&document.identity().partition, key))
        });
        let saved = self.saved.document_by_uri(uri);
        let saved_key = saved.and_then(|document| {
            Some((
                &document.partition,
                super::document_key_for_saved(document)?,
            ))
        });
        if let Some(document) = open
            .into_iter()
            .chain(saved_key)
            .find_map(|(partition, key)| {
                self.effective_open_document_for_partition_key(partition, &key)
            })
        {
            return Some(self.publish_open_document(document));
        }
        if let Some(document) = saved {
            return Some(self.publish_saved_document(document));
        }
        uri_to_file_path(uri)
            .is_some_and(|path| is_recite_path(&path))
            .then(|| self.clear(uri))
    }

    fn clear(&self, uri: &Uri) -> DiagnosticRefresh {
        DiagnosticRefresh::Clear {
            uri: uri.clone(),
            version: None,
            generation: self.generation,
        }
    }

    fn refresh_project_manifest(
        &mut self,
        saved: Arc<SavedProjectIndex>,
    ) -> Result<Vec<DiagnosticRefresh>, AuthoringError> {
        let old_manifest_diagnostics = self.saved.manifest_diagnostics().clone();
        let mut old_retired: BTreeMap<String, BTreeSet<String>> = self
            .partitions
            .iter()
            .map(|(id, partition)| (id.clone(), partition.retired_schema_uris.clone()))
            .collect();
        let old_partition_ids = self.partitions.keys().cloned().collect::<BTreeSet<_>>();
        let old_schemas = self
            .partitions
            .iter()
            .map(|(id, partition)| (id.clone(), partition.schema.clone()))
            .collect::<BTreeMap<_, _>>();
        let old_retired_workspace = self.retired_schema_uris.clone();
        let old_retired_targets = self.retired_schema_targets.clone();
        let old_documents = self.documents.clone();
        let schema_paths = schema_paths_for_saved(&saved, self.schema_override_path.as_ref());
        let mut schemas = schema_paths
            .iter()
            .map(|(id, path)| {
                let schema = old_schemas
                    .get(id)
                    .filter(|old| old.configured_path() == path.as_deref())
                    .map_or_else(|| SchemaIndex::load(path.clone()), SchemaIndex::base);
                (id.clone(), schema)
            })
            .collect::<BTreeMap<_, _>>();
        carry_schema_authorities(&old_schemas, &mut schemas);
        for (id, old) in &old_schemas {
            let changed = schemas
                .get(id)
                .is_some_and(|new| old.configured_path() != new.configured_path());
            if changed {
                old_retired.entry(id.clone()).or_default().extend(
                    old_documents
                        .documents()
                        .filter(|document| old.matches_uri(&document.identity().uri))
                        .map(|document| document.identity().uri.as_str().to_owned()),
                );
            }
        }
        let (old_retired, retired_workspace, retired_targets) = update_retired_schema_state(
            &self.partitions,
            &old_documents,
            &schemas,
            old_retired,
            old_retired_workspace.clone(),
            old_retired_targets.clone(),
        );
        self.retired_schema_uris = retired_workspace;
        self.retired_schema_targets = retired_targets;
        let mut documents = self.documents.clone();
        self.refresh_open_identities(&saved, &mut documents);
        if let Err(error) = self.rebuild_for_documents_with_schemas_and_retired(
            saved,
            documents,
            &schemas,
            &old_retired,
        ) {
            self.retired_schema_uris = old_retired_workspace;
            self.retired_schema_targets = old_retired_targets;
            return Err(error);
        }
        self.schema_paths = schema_paths;

        let mut refreshes = manifest_refreshes(self, &old_manifest_diagnostics);
        for (id, old) in old_schemas {
            let Some(new) = self.partitions.get_mut(&id) else {
                refreshes.extend(clear_old_schema(self, &old, &old_documents));
                continue;
            };
            if old.configured_path() != new.schema.configured_path() {
                let old_open = old_documents
                    .documents()
                    .filter(|document| old.matches_uri(&document.identity().uri))
                    .collect::<Vec<_>>();
                new.retired_schema_uris.extend(
                    old_open
                        .iter()
                        .map(|document| document.identity().uri.as_str().to_owned()),
                );
                refreshes.extend(old_open.into_iter().map(|document| {
                    DiagnosticRefresh::publish_open(document, Vec::new(), self.generation)
                }));
                if old_documents
                    .documents()
                    .all(|document| !old.matches_uri(&document.identity().uri))
                    && let Some(refresh) = old.clear_refresh(self.generation)
                {
                    refreshes.push(refresh);
                }
            }
            if (new.schema.needs_refresh() || old.needs_refresh())
                && let Some(refresh) = new.schema.refresh_or_clear(self.generation)
            {
                refreshes.push(refresh);
            }
        }
        for (id, partition) in &self.partitions {
            if !old_partition_ids.contains(id)
                && partition.schema.needs_refresh()
                && let Some(refresh) = partition.schema.refresh_or_clear(self.generation)
            {
                refreshes.push(refresh);
            }
        }
        Ok(refreshes)
    }
}

#[path = "project_refresh/tests.rs"]
#[cfg(test)]
mod tests;
