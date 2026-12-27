use std::path::Path;

use super::{SavedProjectIndex, canonical_event_path};

impl SavedProjectIndex {
    pub(crate) fn is_manifest_candidate(&self, path: &Path) -> bool {
        let canonical = canonical_event_path(path).unwrap_or_else(|| path.to_owned());
        if self.manifest_files.contains(&canonical) {
            return true;
        }
        if path.file_name().and_then(|name| name.to_str())
            != Some(recite_config::PROJECT_MANIFEST_FILE)
        {
            return false;
        }
        self.lexical_roots
            .iter()
            .chain(&self.fallback_roots)
            .any(|root| {
                canonical.starts_with(root)
                    || canonical
                        .parent()
                        .is_some_and(|parent| root.starts_with(parent))
            })
    }
}
