use std::fs;
#[cfg(unix)]
use std::os::unix::fs as unix_fs;

use recite_config::{
    Coverage, DiscoveredDocument, DiscoveryDiagnostic, DocumentKey, DocumentKeyError,
    ProjectDiscoveryError, ProjectDiscoveryReport, discover_project,
};
use tempfile::TempDir;

fn manifest(source_roots: &str, excludes: &str) -> String {
    format!(
        "format_version = 1\n\n[discovery]\nsource_roots = {source_roots}\nexcludes = {excludes}\n"
    )
}

fn write(root: &std::path::Path, relative: &str, content: &str) {
    let path = root.join(relative);
    fs::create_dir_all(path.parent().expect("test parent")).expect("test directory");
    fs::write(path, content).expect("test file");
}

fn documents(report: &ProjectDiscoveryReport) -> &[DiscoveredDocument] {
    report.files().expect("complete project").documents()
}

fn readable(report: &ProjectDiscoveryReport) -> &[DiscoveredDocument] {
    let incomplete = report.files().expect_err("incomplete project");
    incomplete.into_readable().documents()
}

#[test]
fn version_and_default_discovery_are_explicit() {
    let temp = TempDir::new().expect("tempdir");
    write(temp.path(), "recite.project.toml", "format_version = 1\n");
    write(temp.path(), "dialogue.recite", ":: start\n");

    let report = discover_project(temp.path()).expect("project discovery");
    assert_eq!(report.manifest().roots().len(), 1);
    assert_eq!(report.manifest().roots()[0].relative(), ".");
    assert_eq!(documents(&report).len(), 1);
    assert_eq!(documents(&report)[0].key().as_str(), "dialogue.recite");
    assert_eq!(report.coverage(), Coverage::Complete);
}

#[test]
fn discovered_keys_use_core_validation_without_changing_values() {
    let temp = TempDir::new().expect("tempdir");
    write(temp.path(), "recite.project.toml", "format_version = 1\n");
    write(temp.path(), "nested/dialogue.recite", ":: start\n");

    let report = discover_project(temp.path()).expect("project discovery");
    assert_eq!(
        documents(&report)[0].key().as_str(),
        "nested/dialogue.recite"
    );
    assert_eq!(
        DocumentKey::new("nested/dialogue.recite")
            .expect("discovered key is valid")
            .as_str(),
        documents(&report)[0].key().as_str()
    );
    assert!(matches!(
        DocumentKey::new("nested/../dialogue.recite"),
        Err(DocumentKeyError::ParentDirectoryComponent { .. })
    ));
}

#[test]
fn missing_and_future_versions_are_typed_and_nearest_malformed_stops_search() {
    let temp = TempDir::new().expect("tempdir");
    let nested = temp.path().join("nested");
    fs::create_dir_all(&nested).expect("nested");
    write(temp.path(), "recite.project.toml", "project = {}\n");

    let missing = nested.join("missing.recite");
    assert!(matches!(
        discover_project(&missing),
        Err(ProjectDiscoveryError::MissingFormatVersion { .. })
    ));

    write(
        temp.path(),
        "nested/recite.project.toml",
        "format_version = 2\n",
    );
    assert!(matches!(
        discover_project(&missing),
        Err(ProjectDiscoveryError::UnsupportedFormatVersion { found: 2, .. })
    ));
    write(
        temp.path(),
        "nested/recite.project.toml",
        "format_version = [\n",
    );
    assert!(matches!(
        discover_project(&missing),
        Err(ProjectDiscoveryError::Malformed { .. })
    ));
}

#[test]
fn explicit_file_and_missing_path_find_the_nearest_manifest() {
    let temp = TempDir::new().expect("tempdir");
    write(temp.path(), "recite.project.toml", "format_version = 1\n");
    write(temp.path(), "src/dialogue.recite", ":: source\n");

    let report =
        discover_project(temp.path().join("src/dialogue.recite")).expect("explicit source path");
    assert_eq!(
        report.manifest().project_root(),
        temp.path().canonicalize().expect("canonical project root")
    );
    let report =
        discover_project(temp.path().join("src/new/dialogue.recite")).expect("missing source path");
    assert_eq!(
        report.manifest().project_root(),
        temp.path().canonicalize().expect("canonical project root")
    );
}

#[test]
fn roots_preserve_order_warn_on_overlap_and_reject_duplicates() {
    let temp = TempDir::new().expect("tempdir");
    write(
        temp.path(),
        "recite.project.toml",
        &manifest(r#"["src", "other", "src/nested"]"#, "[]"),
    );
    write(temp.path(), "src/z.recite", ":: z\n");
    write(temp.path(), "src/nested/a.recite", ":: a\n");
    fs::create_dir_all(temp.path().join("other")).expect("unrelated root");
    let report = discover_project(temp.path()).expect("overlap is a warning");
    assert_eq!(
        documents(&report)
            .iter()
            .map(|doc| doc.key().as_str())
            .collect::<Vec<_>>(),
        ["src/nested/a.recite", "src/z.recite"]
    );
    assert!(
        report
            .diagnostics()
            .iter()
            .any(|diagnostic| matches!(diagnostic, DiscoveryDiagnostic::OverlappingRoot { .. }))
    );
    assert!(report.diagnostics().iter().any(|diagnostic| matches!(
        diagnostic,
        DiscoveryDiagnostic::OverlappingRoot { owner, .. }
            if owner.ends_with("src")
    )));
    assert_eq!(documents(&report)[0].root_index(), 0);
    assert_eq!(report.coverage(), Coverage::Complete);

    write(
        temp.path(),
        "recite.project.toml",
        &manifest(r#"["src", "./src"]"#, "[]"),
    );
    assert!(matches!(
        discover_project(temp.path()),
        Err(ProjectDiscoveryError::DuplicateRoot { .. })
    ));
}

#[test]
fn builtins_custom_excludes_and_unicode_are_deterministic() {
    let temp = TempDir::new().expect("tempdir");
    write(
        temp.path(),
        "recite.project.toml",
        &manifest(r#"["."]"#, r#"["custom/**"]"#),
    );
    for path in [
        "z.recite",
        "a.recite",
        "custom/ignored.recite",
        ".hidden/ignored.recite",
        "target/ignored.recite",
        "build/ignored.recite",
        "generated/ignored.recite",
        "café.recite",
    ] {
        write(temp.path(), path, ":: source\n");
    }
    let report = discover_project(temp.path()).expect("project discovery");
    assert_eq!(
        documents(&report)
            .iter()
            .map(|doc| doc.key().as_str())
            .collect::<Vec<_>>(),
        ["a.recite", "café.recite", "z.recite"]
    );
}

#[test]
fn a_bare_directory_exclude_covers_every_path_beneath_it() {
    let temp = TempDir::new().expect("tempdir");
    write(
        temp.path(),
        "recite.project.toml",
        &manifest(r#"["."]"#, r#"["drafts"]"#),
    );
    write(temp.path(), "kept.recite", ":: kept\n");
    write(temp.path(), "drafts/deep/ignored.recite", ":: ignored\n");
    let report = discover_project(temp.path()).expect("project discovery");
    assert_eq!(documents(&report).len(), 1);

    // Per-path callers (CLI walks, watch events) agree with the directory walk.
    let manifest = report.manifest();
    assert!(manifest.is_excluded("drafts/deep/ignored.recite"));
    assert!(!manifest.is_excluded("drafts.recite"));
    let root = fs::canonicalize(temp.path()).expect("canonical root");
    assert!(!manifest.allows_event_path(&root.join("drafts/deep/ignored.recite")));
    assert!(manifest.allows_event_path(&root.join("kept.recite")));
}

#[test]
fn an_exclude_covering_a_root_or_catalogue_base_is_rejected() {
    for (discovery, pattern) in [
        (
            "source_roots = [\"drafts/live\"]\nexcludes = [\"drafts\"]\n",
            "drafts",
        ),
        (
            "catalogs = [\"l10n/*.po\"]\nexcludes = [\"l10n\"]\n",
            "l10n",
        ),
    ] {
        let temp = TempDir::new().expect("tempdir");
        write(
            temp.path(),
            "recite.project.toml",
            &format!("format_version = 1\n\n[discovery]\n{discovery}"),
        );
        write(temp.path(), "drafts/live/kept.recite", ":: kept\n");
        write(temp.path(), "l10n/fr.po", "");
        let error = discover_project(temp.path()).expect_err("contradictory exclude");
        assert!(
            matches!(&error, ProjectDiscoveryError::InvalidExclude { pattern: found, .. } if found == pattern),
            "{error:?}"
        );
    }
}

#[test]
fn exclude_dot_segments_are_normalized_before_matching() {
    let temp = TempDir::new().expect("tempdir");
    write(
        temp.path(),
        "recite.project.toml",
        &manifest(r#"["."]"#, r#"["./generated/**", "nested/./ignored/**"]"#),
    );
    write(temp.path(), "kept.recite", ":: kept\n");
    write(temp.path(), "generated/ignored.recite", ":: ignored\n");
    write(temp.path(), "nested/ignored/ignored.recite", ":: ignored\n");
    let report = discover_project(temp.path()).expect("project discovery");
    assert_eq!(
        report
            .manifest()
            .excludes()
            .iter()
            .map(String::as_str)
            .collect::<Vec<_>>(),
        ["generated/**", "nested/ignored/**"]
    );
    assert_eq!(documents(&report).len(), 1);
}

#[test]
fn invalid_utf8_source_is_retained_as_partial_coverage() {
    let temp = TempDir::new().expect("tempdir");
    write(temp.path(), "recite.project.toml", "format_version = 1\n");
    fs::write(temp.path().join("broken.recite"), [0xff, 0xfe]).expect("invalid source");

    let report = discover_project(temp.path()).expect("project discovery");
    assert_eq!(readable(&report), []);
    assert!(
        report
            .diagnostics()
            .iter()
            .any(|diagnostic| matches!(diagnostic, DiscoveryDiagnostic::NonUtf8Source { .. }))
    );
    assert_eq!(report.coverage(), Coverage::Partial);
}

#[test]
fn invalid_roots_and_excludes_reject_windows_and_parent_shapes() {
    let temp = TempDir::new().expect("tempdir");
    for (roots, excludes) in [
        (r#"["/absolute"]"#, "[]"),
        (r#"["C:\\source"]"#, "[]"),
        (r#"["../outside"]"#, "[]"),
        (r#"["."]"#, r#"["!generated/**"]"#),
        (r#"["."]"#, r#"["C:\\generated"]"#),
        (r#"["."]"#, r#"["../generated"]"#),
    ] {
        write(
            temp.path(),
            "recite.project.toml",
            &manifest(roots, excludes),
        );
        let error = discover_project(temp.path()).expect_err("invalid path shape");
        assert!(matches!(
            error,
            ProjectDiscoveryError::InvalidSourceRoot { .. }
                | ProjectDiscoveryError::InvalidExclude { .. }
        ));
    }
}

#[cfg(unix)]
#[test]
fn symlink_directories_are_not_recurred_and_outside_files_are_reported() {
    use unix_fs::symlink;

    let temp = TempDir::new().expect("tempdir");
    let outside = TempDir::new().expect("outside tempdir");
    write(temp.path(), "recite.project.toml", "format_version = 1\n");
    write(temp.path(), "real/inside.recite", ":: source\n");
    write(outside.path(), "outside.recite", ":: source\n");
    symlink(temp.path().join("real"), temp.path().join("linked-dir")).expect("directory link");
    symlink(
        outside.path().join("outside.recite"),
        temp.path().join("outside.recite"),
    )
    .expect("file link");
    let report = discover_project(temp.path()).expect("project discovery");
    assert_eq!(
        readable(&report)
            .iter()
            .map(|doc| doc.key().as_str())
            .collect::<Vec<_>>(),
        ["real/inside.recite"]
    );
    assert!(
        report
            .diagnostics()
            .iter()
            .any(|diagnostic| matches!(diagnostic, DiscoveryDiagnostic::FileOutsideProject { .. }))
    );
    assert_eq!(report.coverage(), Coverage::Partial);
}

#[cfg(unix)]
#[test]
fn symlink_files_must_remain_inside_their_configured_source_root() {
    use unix_fs::symlink;

    let temp = TempDir::new().expect("tempdir");
    write(
        temp.path(),
        "recite.project.toml",
        &manifest(r#"["src"]"#, "[]"),
    );
    write(temp.path(), "docs/outside.recite", ":: outside\n");
    fs::create_dir_all(temp.path().join("src")).expect("source root");
    symlink(
        temp.path().join("docs/outside.recite"),
        temp.path().join("src/link.recite"),
    )
    .expect("source link");

    let report = discover_project(temp.path()).expect("project discovery");
    assert_eq!(readable(&report), []);
    assert!(report.diagnostics().iter().any(|diagnostic| matches!(
        diagnostic,
        DiscoveryDiagnostic::FileOutsideProject { path, target }
            if path.ends_with("src/link.recite") && target.ends_with("docs/outside.recite")
    )));
    assert_eq!(report.coverage(), Coverage::Partial);
}

#[cfg(unix)]
#[test]
fn canonical_symlink_targets_cannot_bypass_excludes() {
    use unix_fs::symlink;

    let temp = TempDir::new().expect("tempdir");
    write(
        temp.path(),
        "recite.project.toml",
        &manifest(r#"["src"]"#, r#"["src/vendor/**"]"#),
    );
    write(temp.path(), "src/vendor/target.recite", ":: target\n");
    fs::create_dir_all(temp.path().join("src")).expect("source root");
    symlink(
        temp.path().join("src/vendor/target.recite"),
        temp.path().join("src/link.recite"),
    )
    .expect("excluded target link");

    let report = discover_project(temp.path()).expect("project discovery");
    assert_eq!(documents(&report), []);
    assert_eq!(report.coverage(), Coverage::Complete);
}

#[test]
#[expect(deprecated, reason = "0.3.1 accessors keep their results until 0.4.0")]
fn deprecated_accessors_still_give_the_readable_files() {
    let temp = TempDir::new().expect("tempdir");
    write(
        temp.path(),
        "recite.project.toml",
        "format_version = 1\n\n[discovery]\ncatalogs = [\"*.po\"]\nfixtures = [\"*.toml\"]\n",
    );
    write(temp.path(), "a.recite", ":: a\n");
    write(temp.path(), "fr.po", "");
    write(temp.path(), "run.toml", "");
    fs::write(temp.path().join("broken.recite"), [0xff, 0xfe]).expect("invalid source");

    let report = discover_project(temp.path()).expect("project discovery");
    assert_eq!(report.documents(), readable(&report));
    assert_eq!(report.documents().len(), 1);
    assert_eq!(report.catalogs().len(), 1);
    let manifest = report.manifest();
    assert_eq!(manifest.discover_catalogs().0, report.catalogs());
    assert_eq!(manifest.discover_fixtures().0.len(), 1);
}

#[cfg(unix)]
#[test]
fn only_linked_sources_and_folders_from_outside_make_a_project_incomplete() {
    use unix_fs::symlink;

    let temp = TempDir::new().expect("tempdir");
    let outside = TempDir::new().expect("outside tempdir");
    write(temp.path(), "recite.project.toml", "format_version = 1\n");
    write(temp.path(), "main.recite", ":: main\n");
    write(outside.path(), "tavern.ogg", "");
    write(outside.path(), "shared/extra.recite", ":: extra\n");

    symlink(
        outside.path().join("tavern.ogg"),
        temp.path().join("tavern.ogg"),
    )
    .expect("asset link");
    let report = discover_project(temp.path()).expect("project discovery");
    assert_eq!(documents(&report).len(), 1);

    symlink(outside.path().join("shared"), temp.path().join("shared")).expect("folder link");
    let report = discover_project(temp.path()).expect("project discovery");
    assert_eq!(readable(&report).len(), 1);
    assert!(matches!(
        report.diagnostics(),
        [DiscoveryDiagnostic::FileOutsideProject { path, .. }] if path.ends_with("shared")
    ));
}

#[cfg(target_os = "linux")]
#[test]
fn a_name_that_is_not_utf8_matters_only_for_a_file_the_project_uses() {
    use std::os::unix::ffi::OsStrExt;

    let named = |bytes| std::ffi::OsStr::from_bytes(bytes);
    let temp = TempDir::new().expect("tempdir");
    write(
        temp.path(),
        "recite.project.toml",
        "format_version = 1\n\n[discovery]\ncatalogs = [\"**/*.po\"]\n",
    );
    write(temp.path(), "main.recite", ":: main\n");
    let folder = temp.path().join(named(b"\xe9t\xe9"));
    fs::create_dir(&folder).expect("folder");
    fs::write(folder.join("song.ogg"), "").expect("asset");
    fs::write(temp.path().join(named(b"\xe9.png")), "").expect("asset");
    let report = discover_project(temp.path()).expect("project discovery");
    assert_eq!(documents(&report).len(), 1);

    fs::write(folder.join("menu.recite"), ":: menu\n").expect("source");
    fs::write(folder.join("fr.po"), "").expect("catalogue");
    let report = discover_project(temp.path()).expect("project discovery");
    assert_eq!(readable(&report).len(), 1);
    assert!(matches!(
        report.diagnostics(),
        [
            DiscoveryDiagnostic::NonUtf8Path { path: catalog },
            DiscoveryDiagnostic::NonUtf8Path { path: source },
        ] if catalog.ends_with("fr.po") && source.ends_with("menu.recite")
    ));
}
