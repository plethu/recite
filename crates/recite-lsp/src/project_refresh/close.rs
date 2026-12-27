use std::sync::Arc;

use super::super::{DiagnosticRefresh, LspWorkspace};

impl LspWorkspace {
    pub(crate) fn close(&mut self, uri: &lsp_types::Uri) -> Vec<DiagnosticRefresh> {
        if self.documents.document(uri).is_none() {
            return Vec::new();
        }
        // From here the file on disk counts, which may have changed unannounced.
        let mut refreshes = if self.schema_partition_id(uri).is_none() {
            self.refresh_files([uri])
        } else {
            Vec::new()
        };
        let closed = self.close_document(uri);
        refreshes.retain(|refresh| {
            refresh.uri() != uri && closed.iter().all(|closed| closed.uri() != refresh.uri())
        });
        refreshes.extend(closed);
        refreshes
    }

    fn close_document(&mut self, uri: &lsp_types::Uri) -> Vec<DiagnosticRefresh> {
        let old_schema_authority = self.schema_authority_for_uri(uri);
        let mut documents = self.documents.clone();
        let Some(closed) = documents.close(uri) else {
            return Vec::new();
        };
        let closed_key = super::super::document_key_for_open(&closed);
        let saved = Arc::clone(&self.saved);
        let was_retired = self.is_retired_schema_alias(uri);
        let retired_target = self
            .retired_schema_targets
            .get(uri.as_str())
            .cloned()
            .or_else(|| {
                was_retired
                    .then(|| closed.identity().saved_path.as_deref())
                    .flatten()
                    .map(crate::paths::stable_path_identity)
            });
        self.refresh_open_identities(&saved, &mut documents);
        let old_retired_workspace = self.retired_schema_uris.clone();
        let old_retired_targets = self.retired_schema_targets.clone();
        self.retired_schema_uris.remove(uri.as_str());
        let mut retired = self
            .partitions
            .iter()
            .map(|(id, partition)| (id.clone(), partition.retired_schema_uris.clone()))
            .collect::<std::collections::BTreeMap<_, _>>();
        for uris in retired.values_mut() {
            uris.remove(uri.as_str());
        }
        if let Some(target) = retired_target.as_deref() {
            let target_remains_open = documents.documents().any(|document| {
                self.retired_schema_targets
                    .get(document.identity().uri.as_str())
                    .is_some_and(|candidate| candidate == target)
                    || document
                        .identity()
                        .saved_path
                        .as_deref()
                        .is_some_and(|path| {
                            crate::paths::stable_path_identity(path) == target
                                && (self
                                    .retired_schema_uris
                                    .contains(document.identity().uri.as_str())
                                    || self.partitions.values().any(|partition| {
                                        partition
                                            .retired_schema_uris
                                            .contains(document.identity().uri.as_str())
                                    }))
                        })
            });
            if !target_remains_open {
                self.retired_schema_targets
                    .retain(|_, candidate| candidate != target);
                // URI retirement contains only open documents, and the closed
                // URI was removed above. No URI mapped to this target remains
                // open, so only its longer-lived target entries need cleanup.
            }
        }
        if self
            .rebuild_for_documents_with_schemas_and_retired(
                saved,
                documents,
                &self.partition_schemas(),
                &retired,
            )
            .is_err()
        {
            self.retired_schema_uris = old_retired_workspace;
            self.retired_schema_targets = old_retired_targets;
            return Vec::new();
        }
        if old_schema_authority.is_some() {
            // Only the target's active owner had published schema diagnostics.
            // Closing another open alias must not republish the owner under a
            // closed URI (or clear an URI that was never published).
            if old_schema_authority.as_ref() != Some(uri) {
                return Vec::new();
            }
            return self.schema_transition(old_schema_authority, self.schema_refresh_for_uri(uri));
        }
        let remaining_open = closed_key
            .as_ref()
            .and_then(|key| {
                self.effective_open_document_for_partition_key(&closed.identity().partition, key)
            })
            .or_else(|| {
                let closed_path = closed.identity().saved_path.as_ref()?;
                self.documents
                    .documents()
                    .find(|document| document.identity().saved_path.as_ref() == Some(closed_path))
            });
        let successor = if let Some(document) = remaining_open {
            Some(self.publish_open_document(document))
        } else if was_retired {
            None
        } else {
            self.saved
                .document_by_uri(uri)
                .map(|document| self.publish_saved_document(document))
        };
        // A link's diagnostics were published at its own URI, which nothing else clears.
        let cleared = successor
            .as_ref()
            .is_none_or(|refresh| refresh.uri() != uri)
            .then(|| self.clear(uri));
        cleared.into_iter().chain(successor).collect()
    }
}
