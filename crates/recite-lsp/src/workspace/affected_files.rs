use std::path::Path;

use super::{SavedProjectIndex, canonical_event_path};
use crate::paths::is_recite_path;

impl SavedProjectIndex {
    /// Whether creating, changing or deleting the file or folder at `path` can change what the
    /// project's files are or say. Manifests and schemas are recognised separately. While part of
    /// a project couldn't be read, any file may be the one that repairs it.
    pub(crate) fn is_affected_by(&self, path: &Path) -> bool {
        let canonical = canonical_event_path(path);
        let path = canonical.as_deref().unwrap_or(path);
        let relevant = is_project_file(path)
            || self.may_be_folder(path)
            || self
                .partition_completeness
                .values()
                .any(|complete| !complete);
        relevant && self.is_searched(path)
    }

    /// A deleted folder can't be told from a deleted file on disk, so it counts when it has no
    /// extension or was known to hold project files.
    fn may_be_folder(&self, path: &Path) -> bool {
        path.is_dir()
            || (path.extension().is_none() && !path.exists())
            || self.roots.iter().any(|root| root.starts_with(path))
            || self
                .documents
                .range(path.to_owned()..)
                .next()
                .is_some_and(|(document, _)| document.starts_with(path))
    }

    fn is_searched(&self, path: &Path) -> bool {
        self.lexical_roots.iter().chain(&self.roots).any(|root| {
            root.starts_with(path)
                || path.strip_prefix(root).is_ok_and(|relative| {
                    !relative.components().any(|component| {
                        component
                            .as_os_str()
                            .to_str()
                            .is_some_and(recite_config::is_excluded_source_name)
                    })
                })
        })
    }
}

fn is_project_file(path: &Path) -> bool {
    is_recite_path(path) || path.extension().is_some_and(|extension| extension == "po")
}
