use std::path::Path;

pub(super) fn is_generated_output_path(path: &Path) -> bool {
    path.extension()
        .is_some_and(|extension| extension == "recitec")
        || path
            .file_name()
            .and_then(|name| name.to_str())
            .is_some_and(|name| name.starts_with('.') && name.ends_with(".tmp"))
}
