use std::fs;
#[cfg(unix)]
use std::os::unix::fs::symlink;

use recite_config::{ProjectDiscoveryError, discover_project};
use tempfile::TempDir;

fn write(root: &std::path::Path, relative: &str, content: &str) {
    let path = root.join(relative);
    fs::create_dir_all(path.parent().expect("test parent")).expect("test directory");
    fs::write(path, content).expect("test file");
}

fn project(fixtures: &str) -> TempDir {
    let temp = TempDir::new().expect("tempdir");
    write(
        temp.path(),
        "recite.project.toml",
        &format!(
            "format_version = 1\n\n[discovery]\nexcludes = [\"fixtures/drafts/**\"]\nfixtures = {fixtures}\n"
        ),
    );
    write(temp.path(), "dialogue.recite", ":: start\n");
    temp
}

#[test]
fn declared_globs_select_sorted_unique_toml_files_when_asked() {
    let temp = project(r#"["fixtures/**/*.toml", "./fixtures/dock.toml"]"#);
    write(temp.path(), "fixtures/dock.toml", "");
    write(temp.path(), "fixtures/night/home.toml", "");
    write(temp.path(), "fixtures/notes.md", "");
    write(temp.path(), "fixtures/drafts/wip.toml", "");
    write(temp.path(), "other/stray.toml", "");
    write(
        temp.path(),
        "fixtures/nested/recite.project.toml",
        "format_version = 1\n",
    );

    let report = discover_project(temp.path()).expect("project discovery");
    let fixtures = report.manifest().find_fixtures().expect("every fixture");
    assert_eq!(
        fixtures
            .iter()
            .map(|fixture| fixture.key().as_str())
            .collect::<Vec<_>>(),
        ["fixtures/dock.toml", "fixtures/night/home.toml"]
    );
    let root = report.manifest().project_root();
    let key = |relative: &str| report.manifest().fixture_key(&root.join(relative));
    assert_eq!(
        key("fixtures/night/unsaved.toml").as_deref(),
        Some("fixtures/night/unsaved.toml")
    );
    for unselected in [
        "fixtures/notes.md",
        "fixtures/drafts/wip.toml",
        "other/stray.toml",
        "fixtures/nested/recite.project.toml",
    ] {
        assert_eq!(key(unselected), None, "{unselected}");
    }
}

#[test]
fn fixtures_are_opt_in() {
    let temp = TempDir::new().expect("tempdir");
    write(temp.path(), "recite.project.toml", "format_version = 1\n");
    write(temp.path(), "fixtures/dock.toml", "");

    let report = discover_project(temp.path()).expect("project discovery");
    assert_eq!(report.manifest().find_fixtures(), Ok(Vec::new()));
}

#[test]
fn invalid_fixture_patterns_fail_discovery() {
    for pattern in [
        r#"["../dock.toml"]"#,
        r#"["/abs/dock.toml"]"#,
        r#"["fixtures/*"]"#,
    ] {
        let temp = project(pattern);
        let error = discover_project(temp.path()).expect_err("invalid fixture pattern");
        assert!(
            matches!(error, ProjectDiscoveryError::InvalidFixture { .. }),
            "{pattern}: {error:?}"
        );
        assert_eq!(error.diagnostic().as_str(), "RECITE_CONFIG119");
    }
}

#[test]
fn an_exclude_may_not_empty_a_fixture_pattern() {
    let temp = project(r#"["fixtures/drafts/*.toml"]"#);
    let error = discover_project(temp.path()).expect_err("excluded fixture base");
    assert!(
        matches!(error, ProjectDiscoveryError::InvalidExclude { .. }),
        "{error:?}"
    );
}

#[cfg(unix)]
#[test]
fn a_fixture_linked_from_outside_the_project_makes_the_list_incomplete() {
    let outside = TempDir::new().expect("outside tempdir");
    write(outside.path(), "dock.toml", "");
    let temp = project(r#"["fixtures/*.toml"]"#);
    write(temp.path(), "fixtures/home.toml", "");
    symlink(
        outside.path().join("dock.toml"),
        temp.path().join("fixtures/dock.toml"),
    )
    .expect("symlink");

    let report = discover_project(temp.path()).expect("project discovery");
    let incomplete = report
        .manifest()
        .find_fixtures()
        .expect_err("incomplete fixtures");
    assert_eq!(incomplete.diagnostics().len(), 1);
    assert_eq!(
        incomplete
            .into_readable()
            .iter()
            .map(|fixture| fixture.key().as_str())
            .collect::<Vec<_>>(),
        ["fixtures/home.toml"]
    );
}
