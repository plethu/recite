#![expect(
    clippy::expect_used,
    reason = "fixture discovery integration tests fail fast on filesystem fixture setup; standalone test targets are outside clippy.toml's test allowance"
)]

use std::fs;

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
    let (fixtures, diagnostics) = report.manifest().discover_fixtures();
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
    assert_eq!(
        fixtures
            .iter()
            .map(|fixture| fixture.key().as_str())
            .collect::<Vec<_>>(),
        ["fixtures/dock.toml", "fixtures/night/home.toml"]
    );
}

#[test]
fn fixtures_are_opt_in() {
    let temp = TempDir::new().expect("tempdir");
    write(temp.path(), "recite.project.toml", "format_version = 1\n");
    write(temp.path(), "fixtures/dock.toml", "");

    let report = discover_project(temp.path()).expect("project discovery");
    assert!(report.manifest().discover_fixtures().0.is_empty());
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
