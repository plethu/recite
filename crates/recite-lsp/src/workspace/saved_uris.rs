use std::collections::BTreeMap;
use std::path::PathBuf;

use lsp_types::Uri;
use recite_core::DocumentKey;

use super::{SavedDocument, SavedProjectIndex};
use crate::workspace::document_key_for_saved;

/// The saved files by URI and by key, resolved when the project is read so queries never resolve
/// a path.
#[derive(Default)]
pub(super) struct SavedUris {
    paths: BTreeMap<String, PathBuf>,
    by_key: BTreeMap<String, BTreeMap<DocumentKey, Uri>>,
}

impl SavedUris {
    pub(super) fn new<'a>(documents: impl Iterator<Item = &'a SavedDocument>) -> Self {
        let mut uris = Self::default();
        for document in documents {
            if let Some(key) = document_key_for_saved(document) {
                uris.by_key
                    .entry(document.partition.clone())
                    .or_default()
                    .entry(key)
                    .or_insert_with(|| document.identity.uri.clone());
            }
            for uri in document.query_uris() {
                uris.paths.insert(
                    uri.as_str().to_owned(),
                    document.identity.canonical_path.clone(),
                );
            }
        }
        uris
    }
}

impl SavedProjectIndex {
    /// The file saved at exactly this URI, or one of its aliases.
    pub(in crate::workspace) fn document_at(&self, uri: &str) -> Option<&SavedDocument> {
        self.documents.get(self.uris.paths.get(uri)?)
    }

    pub(in crate::workspace) fn uri_for_key(
        &self,
        partition: &str,
        key: &DocumentKey,
    ) -> Option<&Uri> {
        self.uris.by_key.get(partition)?.get(key)
    }

    #[cfg(feature = "stdio")]
    pub(in crate::workspace) fn uris(&self) -> impl Iterator<Item = &str> {
        self.uris.paths.keys().map(String::as_str)
    }
}
