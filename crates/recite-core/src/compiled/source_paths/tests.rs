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

// `/abs/...` is only absolute on Unix.
#[cfg(unix)]
#[test]
fn absolute_sources_name_themselves() {
    let candidates = project_source_candidates(
        Path::new("/project"),
        Path::new("/project/a.recitec"),
        "/abs/a.recite",
    );
    assert_eq!(candidates, [PathBuf::from("/abs/a.recite")]);
}
