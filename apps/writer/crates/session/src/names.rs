//! How Writer names a source file: its path as written, without the `.recite` every source has.

/// A file by its whole path.
pub fn file_label(key: &str) -> &str {
    key.strip_suffix(".recite").unwrap_or(key)
}

/// A scene by its file's own name, without the folders above it.
pub fn scene_label(key: &str) -> &str {
    file_label(key.rsplit('/').next().unwrap_or(key))
}
