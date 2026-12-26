use super::{LspWorkspace, SavedDocument};
use lsp_types::Uri;
use recite_core::DocumentKey;
use std::collections::{BTreeMap, BTreeSet};

/// Protocol identities frozen alongside the semantic snapshot. Query workers
/// never re-resolve symlinks or discover new ownership while reading it.
#[derive(Default)]
pub(super) struct QueryIndex {
    /// The partitions of open files and schemas. A saved file's partition is stored with it.
    partitions: BTreeMap<String, String>,
    schemas: BTreeSet<String>,
}
impl LspWorkspace {
    pub(super) fn rebuild_query_index(&mut self) {
        let mut index = QueryIndex::default();
        for document in self.documents.documents() {
            let uri = &document.identity().uri;
            index.partitions.insert(
                uri.as_str().to_owned(),
                document.identity().partition.clone(),
            );
            if self.is_schema_document_uri(uri) {
                index.schemas.insert(uri.as_str().to_owned());
            }
        }
        for partition in self.partitions.values() {
            if let Some(uri) = partition.schema.protocol_uri() {
                if self.saved.document_at(uri.as_str()).is_none()
                    && let Some(id) = self.partition_id_for_uri(&uri)
                {
                    index
                        .partitions
                        .entry(uri.as_str().to_owned())
                        .or_insert(id);
                }
                index.schemas.insert(uri.as_str().to_owned());
            }
        }
        self.query_index = std::sync::Arc::new(index);
    }
    pub(super) fn query_partition_for_uri(&self, uri: &lsp_types::Uri) -> Option<&str> {
        self.query_partition(uri.as_str())
    }
    fn query_partition(&self, uri: &str) -> Option<&str> {
        self.query_index
            .partitions
            .get(uri)
            .or_else(|| Some(&self.saved.document_at(uri)?.partition))
            .map(String::as_str)
    }
    pub(super) fn query_is_schema(&self, uri: &lsp_types::Uri) -> bool {
        self.query_index.schemas.contains(uri.as_str())
    }
    pub(super) fn query_saved_document(&self, uri: &lsp_types::Uri) -> Option<&SavedDocument> {
        self.saved.document_at(uri.as_str())
    }
    pub(super) fn query_saved_uri(&self, partition: &str, key: &DocumentKey) -> Option<&Uri> {
        self.saved.uri_for_key(partition, key)
    }
    /// Cached ownership only: the coordinator never resolves paths or parses schemas.
    #[cfg(feature = "stdio")]
    pub(crate) fn query_scopes(&self) -> BTreeMap<String, String> {
        self.saved
            .uris()
            .chain(self.query_index.partitions.keys().map(String::as_str))
            .filter(|uri| !self.query_index.schemas.contains(*uri))
            .filter_map(|uri| Some((uri.to_owned(), self.query_partition(uri)?.to_owned())))
            .collect()
    }
}
