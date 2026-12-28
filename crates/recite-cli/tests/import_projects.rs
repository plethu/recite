#![cfg(test)]
//! `recite import` with a folder, a Yarn Spinner project, or an Ink file that includes others.
use std::fs;
use std::path::Path;

use tempfile::TempDir;

use crate::support;
use support::*;

/// Files as their paths and contents, in a new folder.
fn folder(files: &[(&str, &str)]) -> TempDir {
    let temp = TempDir::new().expect("tempdir");
    for (path, contents) in files {
        write_file(temp.path(), path, contents);
    }
    temp
}

/// Imports `named` into `out`, and gives its sources and the block it starts at.
fn import(folder: &Path, named: &[&str]) -> (Vec<String>, String) {
    let import = run(recite()
        .current_dir(folder)
        .arg("import")
        .args(named)
        .args(["--accept-partial", "--output", "out"]));
    import.assert_success();
    let project = folder.join("out");
    let manifest = fs::read_to_string(project.join("recite.project.toml")).expect("manifest");
    let start = manifest
        .lines()
        .find_map(|line| line.strip_prefix("block = "));
    let mut files = Vec::new();
    list(&project.join("src"), "", &mut files);
    files.sort();
    let start = start.unwrap_or_else(|| panic!("no start in {manifest}"));
    (files, start.trim_matches('"').to_owned())
}

fn list(folder: &Path, before: &str, files: &mut Vec<String>) {
    for entry in fs::read_dir(folder).expect("folder") {
        let entry = entry.expect("entry");
        let name = format!("{before}{}", entry.file_name().to_string_lossy());
        if entry.path().is_dir() {
            list(&entry.path(), &format!("{name}/"), files);
        } else {
            files.push(name);
        }
    }
}

fn refusal(folder: &Path, named: &[&str]) -> String {
    let import = run(recite().current_dir(folder).arg("import").args(named));
    import.assert_failure();
    stderr(&import).to_owned()
}

const YARN: &str = "title: Start\n---\nHi.\n<<jump Dock>>\n===\n";
const DOCK: &str = "title: Dock\n---\nWater.\n===\n";

#[test]
fn a_folder_is_a_story_that_starts_at_its_start() {
    let temp = folder(&[
        ("story/a/dock.yarn", DOCK),
        ("story/start.yarn", YARN),
        ("story/items.json", r#"[{"name": "loaf"}]"#),
    ]);
    for named in ["story", "./story/"] {
        let (files, start) = import(temp.path(), &[named]);
        assert_eq!(files, ["a/dock.recite", "start.recite"]);
        assert_eq!(start, "Start");
        fs::remove_dir_all(temp.path().join("out")).expect("remove");
    }
}

#[test]
fn a_folder_with_stories_from_two_tools_needs_to_know_which() {
    let temp = folder(&[("story/a.yarn", YARN), ("story/b.ink", "Hi.\n-> END\n")]);
    let refused = refusal(temp.path(), &["story"]);
    assert!(refused.contains("--from"), "{refused}");
    let (files, _) = import(temp.path(), &["story", "--from", "ink"]);
    assert_eq!(files, ["b.recite"]);
}

#[test]
fn a_folder_with_no_story_is_refused() {
    let temp = folder(&[("story/notes.txt", "Hi.")]);
    let refused = refusal(temp.path(), &["story"]);
    assert!(
        refused.contains("no dialogue to import in story"),
        "{refused}"
    );
}

#[test]
fn a_yarn_spinner_project_says_which_scripts_it_has() {
    let project = r#"{
        "projectFileVersion": 3,
        "sourceFiles": ["Story/**/*.yarn", "../shared/*.yarn"],
        "excludeFiles": ["**/old/*"],
        "baseLanguage": "en"
    }"#;
    let files = [
        ("game/Bakery.yarnproject", project),
        ("game/Story/build/start.yarn", YARN),
        ("game/Story/old/start.yarn", YARN),
        ("game/tests/start.yarn", YARN),
        ("shared/dock.yarn", DOCK),
    ];
    for named in ["game/Bakery.yarnproject", "game"] {
        let temp = folder(&files);
        let (files, start) = import(temp.path(), &[named]);
        assert_eq!(
            files,
            ["game/Story/build/start.recite", "shared/dock.recite"]
        );
        assert_eq!(start, "Start");
    }
}

#[test]
fn a_yarn_spinner_project_that_cannot_be_read_is_refused() {
    for (project, problem) in [
        ("sourceFiles", "can't read Bakery.yarnproject"),
        (r#"{"sourceFiles": ["/a.yarn"]}"#, "`/a.yarn`"),
        (r#"{"sourceFiles": ["b/*.yarn"]}"#, "no dialogue to import"),
    ] {
        let temp = folder(&[("Bakery.yarnproject", project), ("a.yarn", YARN)]);
        let refused = refusal(temp.path(), &["Bakery.yarnproject"]);
        assert!(refused.contains(problem), "{project}\n{refused}");
    }
}

/// Ink finds every file from the folder of the first one.
#[test]
fn an_ink_file_brings_the_files_it_includes() {
    let files = [
        (
            "ink/main.ink",
            "INCLUDE more/dock.ink\n// INCLUDE old.ink\n-> quay\n=== quay\nHi.\n-> dock\n",
        ),
        (
            "ink/more/dock.ink",
            "INCLUDE ../town.ink\nINCLUDE more/sea.ink\n=== dock\n-> sea\n",
        ),
        (
            "ink/more/sea.ink",
            "INCLUDE main.ink\n=== sea\nWater.\n-> town\n",
        ),
        ("town.ink", "=== town\nBye.\n-> END\n"),
        ("ink/old.ink", "=== old\nOld.\n-> END\n"),
    ];
    let temp = folder(&files[..4]);
    let (sources, start) = import(temp.path(), &["ink/main.ink"]);
    assert_eq!(
        sources,
        [
            "ink/main.recite",
            "ink/more/dock.recite",
            "ink/more/sea.recite",
            "town.recite"
        ],
        "`../town.ink` starts from the folder of `main.ink`"
    );
    assert_eq!(start, "quay");
}

#[test]
fn a_folder_of_ink_starts_at_the_file_that_includes_the_others() {
    let temp = folder(&[
        ("story/a.ink", "=== dock\nWater.\n-> END\n"),
        (
            "story/main.ink",
            "INCLUDE a.ink\n-> quay\n=== quay\nHi.\n-> dock\n",
        ),
    ]);
    let (files, start) = import(temp.path(), &["story"]);
    assert_eq!(files, ["a.recite", "main.recite"]);
    assert_eq!(start, "quay");
}

#[test]
fn the_instructions_check_what_was_imported() {
    let temp = folder(&[
        (
            "story/start.yarn",
            "title: Start\n---\nHi.\n<<once>>\nOh.\n<<endonce>>\n===\n",
        ),
        ("story/dock.yarn", DOCK),
    ]);
    import(temp.path(), &["story"]);
    let project = temp.path().join("out");
    let instructions = fs::read_to_string(project.join("MIGRATION.md")).expect("instructions");
    let command = "recite import ../story --from yarn --check .";
    assert!(instructions.contains(command), "{instructions}");
    let check = run(recite()
        .current_dir(&project)
        .args(["import", "../story", "--check", "."]));
    check.assert_failure();
    check.assert_stderr_contains("\"Oh.\" isn't in the project");
}
