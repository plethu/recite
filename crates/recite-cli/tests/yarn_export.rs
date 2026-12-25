#![cfg(test)]
//! `recite export --format yarn`.

use std::path::Path;

use tempfile::TempDir;

use crate::support;
use support::*;

const MANIFEST: &str = concat!(
    "format_version = 1\n\n",
    "[discovery]\n",
    "catalogs = [\"locales/*.po\"]\n\n",
    "[[scenes]]\n",
    "id = \"mill\"\n",
    "asset = \"build/mill.recitec\"\n",
    "block = \"mill.road\"\n",
    "participants = [\"hale\"]\n",
);

const CATALOG: &str = concat!(
    "msgid \"\"\n",
    "msgstr \"\"\n",
    "\"Language: fr\\n\"\n",
    "\"Content-Type: text/plain; charset=UTF-8\\n\"\n\n",
    "msgctxt \"shut\"\n",
    "msgid \"The mill road's shut.\"\n",
    "msgstr \"La route du moulin est fermée.\"\n",
);

/// A project named `mill` whose first block is `block`, in a new folder to run commands from.
fn workspace(block: &str) -> TempDir {
    let temp = TempDir::new().expect("tempdir");
    let root = temp.path().join("mill");
    write_file(
        &root,
        "recite.project.toml",
        &MANIFEST.replace("mill.road", block),
    );
    write_file(
        &root,
        "src/main.recite",
        &format!(":: {block} default speaker=hale\n> @shut\n  The mill road's shut.\n-> END\n"),
    );
    write_file(&root, "locales/fr.po", CATALOG);
    temp
}

fn export(from: &Path, args: &[&str]) -> std::process::Output {
    let mut command = recite();
    command
        .current_dir(from)
        .args(["export", "mill", "--format", "yarn"])
        .args(args);
    run(&mut command)
}

#[test]
fn a_preview_writes_nothing_and_gives_the_command_that_does() {
    let temp = workspace("road");
    let output = export(temp.path(), &[]);
    output.assert_success();
    let shown = stderr(&output);
    assert!(
        shown.contains("src/main.recite becomes main.yarn: 1 block, 1 line, 0 choices"),
        "{shown}"
    );
    assert!(shown.contains("scenes start at: road"), "{shown}");
    assert!(
        shown.ends_with("  recite export mill --format yarn --output mill-yarn\n"),
        "{shown}"
    );
    assert!(!temp.path().join("mill-yarn").exists());
}

#[test]
fn a_project_is_written_with_its_translations() {
    let temp = workspace("road");
    export(temp.path(), &["--output", "out"]).assert_success();
    let read = |path: &str| {
        std::fs::read_to_string(temp.path().join("out").join(path)).expect("exported file")
    };
    assert_eq!(
        read("main.yarn"),
        "title: road\n---\nhale: The mill road's shut. #line:shut\n===\n"
    );
    assert!(read("locales/fr.csv").contains("fr,line:shut,hale: La route du moulin est fermée.,"));
    assert!(read("mill.yarnproject").contains("\"strings\": \"locales/fr.csv\""));
}

#[test]
fn an_existing_folder_is_left_alone() {
    let temp = workspace("road");
    std::fs::create_dir(temp.path().join("out")).expect("folder");
    export(temp.path(), &["--output", "out"]).assert_failure();
    let left = std::fs::read_dir(temp.path().join("out"))
        .expect("folder")
        .count();
    assert_eq!(left, 0);
}

#[test]
fn a_project_yarn_changes_is_written_once_accepted() {
    let temp = workspace("mill.road");
    let refused = export(temp.path(), &["--output", "out"]);
    refused.assert_failure();
    let shown = stderr(&refused);
    assert!(shown.contains("RECITE_EXPORT001"), "{shown}");
    assert!(
        shown.contains("recite export mill --format yarn --accept-partial --output out"),
        "{shown}"
    );
    assert!(!temp.path().join("out").exists());

    export(temp.path(), &["--output", "out", "--accept-partial"]).assert_success();
    assert!(temp.path().join("out/main.yarn").exists());
}

#[test]
fn an_option_of_another_format_is_refused() {
    let temp = workspace("road");
    let locale = export(temp.path(), &["--locale", "fr"]);
    locale.assert_failure();
    let shown = stderr(&locale);
    assert!(
        shown.contains("--locale only works with --format script"),
        "{shown}"
    );

    let mut script = recite();
    script.current_dir(temp.path()).args([
        "export",
        "mill",
        "--output",
        "mill.md",
        "--accept-partial",
    ]);
    let script = run(&mut script);
    script.assert_failure();
    let shown = stderr(&script);
    assert!(
        shown.contains("--accept-partial only works with --format ink, json, twee or yarn"),
        "{shown}"
    );
}
