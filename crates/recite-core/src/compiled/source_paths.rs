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
mod tests {
    use super::project_source_candidates;
    use std::path::{Path, PathBuf};

    #[test]
    fn relative_sources_walk_from_the_asset_to_the_project_root() {
        let root = Path::new("/project");
        let candidates = project_source_candidates(
            root,
            Path::new("/project/build/scenes/intro.recitec"),
            "intro.recite",
        );
        assert_eq!(
            candidates,
            [
                "/project/build/scenes/intro.recite",
                "/project/build/intro.recite",
                "/project/intro.recite",
            ]
            .map(PathBuf::from)
        );
    }

    #[test]
    fn assets_outside_the_root_still_try_the_root_once() {
        let candidates = project_source_candidates(
            Path::new("/project"),
            Path::new("/elsewhere/a.recitec"),
            "a.recite",
        );
        assert_eq!(
            candidates,
            ["/elsewhere/a.recite", "/a.recite", "/project/a.recite"].map(PathBuf::from)
        );
    }

    #[test]
    fn absolute_sources_name_themselves() {
        let candidates = project_source_candidates(
            Path::new("/project"),
            Path::new("/project/a.recitec"),
            "/abs/a.recite",
        );
        assert_eq!(candidates, [PathBuf::from("/abs/a.recite")]);
    }
}
