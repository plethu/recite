#![cfg(test)]

use std::collections::BTreeMap;
use std::fs;
#[cfg(unix)]
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};

use tempfile::TempDir;

use crate::support;
use support::*;

const READABLE: &str = "dialogue/start.recite";

/// A project where one source isn't UTF-8, so nothing can be said about the project as a whole.
fn project() -> TempDir {
    let temp = TempDir::new().expect("tempdir");
    write_project_manifest(temp.path(), "");
    write_recite(
        temp.path(),
        READABLE,
        ":: start default\n> @ffee6p8\n  Start.\n",
    );
    fs::write(temp.path().join("dialogue/unreadable.recite"), [0xff, 0xfe])
        .expect("non-UTF-8 source");
    temp
}

fn files(root: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    let mut files = BTreeMap::new();
    let mut folders = vec![root.to_owned()];
    while let Some(folder) = folders.pop() {
        for entry in fs::read_dir(folder).expect("project folder") {
            let path = entry.expect("project entry").path();
            if path.is_dir() {
                folders.push(path);
            } else {
                let bytes = fs::read(&path).expect("project file");
                files.insert(path, bytes);
            }
        }
    }
    files
}

#[test]
fn every_command_that_reads_the_project_reports_a_source_it_could_not_read() {
    let temp = project();
    let before = files(temp.path());
    for arguments in [
        &["validate"][..],
        &["validate", READABLE],
        &["prose", "check"],
        &["fmt"],
        &["fmt", "--check"],
        &["compile"],
        &["compile", "--output", "out.recitec"],
        &["extract"],
        &["extract", "--output", "out.pot"],
        &["catalog", "status"],
        &["recording", "status"],
        &["id", "assign"],
        &["id", "rename", "ffee6p8", "renamed"],
        &["block", "rename", "start", "renamed"],
        &["project", "validate"],
        &["project", "upgrade"],
        &["export", "--to", "script"],
        &["stats"],
    ] {
        let output = run(recite().args(arguments).current_dir(temp.path()));
        let shown = format!("{arguments:?}: {}", stderr(&output));
        assert_eq!(output.status.code(), Some(1), "{shown}");
        assert!(shown.contains("error[RECITE_CONFIG115]"), "{shown}");
        assert!(shown.contains("dialogue/unreadable.recite:1:1"), "{shown}");
        assert_eq!(files(temp.path()), before, "{arguments:?} wrote something");
    }
}

#[test]
fn structured_commands_return_the_unreadable_source_as_a_diagnostic() {
    let temp = project();
    for arguments in [
        &["validate"][..],
        &["validate", READABLE],
        &["prose", "check"],
        &["fmt"],
        &["compile", "--output", "out.recitec"],
        &["extract"],
        &["block", "rename", "start", "renamed"],
    ] {
        let output = run(recite()
            .args(arguments)
            .args(["--format", "structured"])
            .current_dir(temp.path()));
        assert_eq!(output.status.code(), Some(1), "{arguments:?}");
        let records = records(&output);
        let result = records.last().expect("a result record");
        assert_eq!(
            result["status"], "content_diagnostics",
            "{arguments:?}: {result}"
        );
        assert_eq!(
            result["data"]["diagnostics"][0]["code"], "RECITE_CONFIG115",
            "{arguments:?}: {result}"
        );
    }
}

#[test]
fn a_named_source_that_needs_no_other_still_works() {
    let temp = project();
    for arguments in [
        &["fmt", "--check", READABLE][..],
        &["prose", "check", READABLE],
        &["id", "assign", "--dry-run", READABLE],
        &["extract", READABLE],
        &["compile", READABLE, "--output", "out.recitec"],
    ] {
        recite()
            .args(arguments)
            .current_dir(temp.path())
            .assert_success();
    }
}

#[cfg(unix)]
#[test]
fn commands_that_run_the_projects_fixtures_report_one_they_could_not_reach() {
    let outside = TempDir::new().expect("outside tempdir");
    write_file(outside.path(), "dock.toml", "");
    let temp = TempDir::new().expect("tempdir");
    write_project_manifest(
        temp.path(),
        concat!(
            "[discovery]\n",
            "fixtures = [\"tests/*.toml\"]\n",
            "[[scenes]]\n",
            "id = \"start\"\n",
            "asset = \"build/start.recitec\"\n",
            "block = \"start\"\n",
        ),
    );
    write_recite(
        temp.path(),
        READABLE,
        ":: start default\n> @ffee6p8\n  Start.\n",
    );
    fs::create_dir_all(temp.path().join("tests")).expect("fixture folder");
    symlink(
        outside.path().join("dock.toml"),
        temp.path().join("tests/dock.toml"),
    )
    .expect("symlink");

    for arguments in [
        &["project", "validate"][..],
        &["project", "upgrade"],
        &["coverage"],
        &["id", "rename", "ffee6p8", "renamed"],
        &["block", "rename", "start", "renamed"],
    ] {
        let output = run(recite().args(arguments).current_dir(temp.path()));
        let shown = format!("{arguments:?}: {}", stderr(&output));
        assert_eq!(output.status.code(), Some(1), "{shown}");
        assert!(shown.contains("tests/dock.toml"), "{shown}");
        assert!(shown.contains("error[RECITE_CONFIG"), "{shown}");
    }
}
