use std::path::{Path, PathBuf};

/// Files a compiled asset's recorded source path may name, most specific first.
///
/// An absolute source path names itself. A relative one is tried against each
/// directory from the asset's own up to `project_root`, then against
/// `project_root` itself, so assets built from either the asset directory or the
/// project root resolve. The caller reads the first candidate that exists.
#[must_use]
pub fn project_source_candidates(
    project_root: &Path,
    asset_path: &Path,
    source_path: &str,
) -> Vec<PathBuf> {
    let source_path = Path::new(source_path);
    if source_path.is_absolute() {
        return vec![source_path.to_owned()];
    }

    let mut candidates = Vec::new();
    let mut push_unique = |candidate: PathBuf| {
        if !candidates.contains(&candidate) {
            candidates.push(candidate);
        }
    };
    let mut ancestor = asset_path.parent();
    while let Some(directory) = ancestor {
        push_unique(directory.join(source_path));
        if directory == project_root {
            break;
        }
        ancestor = directory.parent();
    }
    push_unique(project_root.join(source_path));
    candidates
}

#[cfg(test)]
mod tests;
