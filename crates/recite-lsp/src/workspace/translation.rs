use std::collections::BTreeMap;
use std::path::Path;
use std::sync::{Arc, Mutex, PoisonError};

use recite_compiler::authoring::{TranslationCatalog, untranslated_blocks};
use recite_config::{Incomplete, PROJECT_MANIFEST_FILE, ProjectManifest};
use recite_core::Diagnostic;
use recite_core::po::{PoDocument, PoStatusIndex};

use super::{LspWorkspace, document_key_for_open};
use crate::documents::OpenDocument;

/// Closed documents are not tracked, so the kept findings are bounded instead.
const MAX_CACHED_DOCUMENTS: usize = 256;

type Catalogs = Arc<Vec<TranslationCatalog>>;

#[derive(Debug, Default)]
pub(super) struct TranslationService {
    catalogs: Mutex<BTreeMap<String, Catalogs>>,
    findings: Mutex<BTreeMap<String, Cached>>,
}

#[derive(Debug)]
struct Cached {
    text: String,
    catalogs: Catalogs,
    findings: Vec<Diagnostic>,
}

impl TranslationService {
    /// Skips unreadable catalogues; `recite catalog status` reports them.
    fn catalogs<'a>(
        &self,
        partition: &str,
        manifest: impl FnOnce() -> Option<&'a ProjectManifest>,
    ) -> Option<Catalogs> {
        let mut projects = self.catalogs.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(catalogs) = projects.get(partition) {
            return Some(Arc::clone(catalogs));
        }
        let manifest = manifest()?;
        let files = manifest
            .find_catalogs()
            .unwrap_or_else(Incomplete::into_readable);
        let catalogs = Arc::new(
            files
                .iter()
                .filter_map(|file| {
                    let text = std::fs::read_to_string(file.path()).ok()?;
                    let status = PoStatusIndex::new(PoDocument::parse(text).ok()?).ok()?;
                    Some(TranslationCatalog::new(file.key().as_str(), status))
                })
                .collect(),
        );
        projects.insert(partition.to_owned(), Arc::clone(&catalogs));
        Some(catalogs)
    }

    fn findings(&self, uri: &str, key: &str, text: &str, catalogs: Catalogs) -> Vec<Diagnostic> {
        let mut documents = self.findings.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(cached) = documents.get(uri)
            && Arc::ptr_eq(&cached.catalogs, &catalogs)
            && cached.text == text
        {
            return cached.findings.clone();
        }
        let findings = untranslated_blocks(key, text, catalogs.iter());
        if documents.len() >= MAX_CACHED_DOCUMENTS {
            documents.clear();
        }
        documents.insert(
            uri.to_owned(),
            Cached {
                text: text.to_owned(),
                catalogs,
                findings: findings.clone(),
            },
        );
        findings
    }

    pub(super) fn file_changed(&self, path: &Path) {
        // Without an extension it may be a folder, whose event stands for everything inside it.
        let catalog = path.extension().is_none_or(|extension| extension == "po");
        if catalog || path.ends_with(PROJECT_MANIFEST_FILE) {
            self.catalogs
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .clear();
        }
    }
}

impl LspWorkspace {
    pub(super) fn translation_diagnostics(
        &self,
        document: &OpenDocument,
        partition: &str,
    ) -> Vec<Diagnostic> {
        let catalogs = self
            .translation
            .catalogs(partition, || self.saved.manifest_for_partition(partition));
        let Some(catalogs) = catalogs.filter(|catalogs| !catalogs.is_empty()) else {
            return Vec::new();
        };
        let Some(key) = document_key_for_open(document) else {
            return Vec::new();
        };
        self.translation.findings(
            document.identity().uri.as_str(),
            key.as_str(),
            document.text(),
            catalogs,
        )
    }

    pub(crate) fn catalog_file_changed(&self, uri: &lsp_types::Uri) {
        if let Some(path) = crate::paths::uri_to_file_path(uri) {
            self.translation.file_changed(&path);
        }
    }
}
