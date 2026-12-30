#![cfg(test)]

use std::fs;
#[cfg(unix)]
use std::os::unix::fs as unix_fs;
use std::path::{Path, PathBuf};
use std::process::Output;

use tempfile::TempDir;

use crate::support;
use support::*;

fn fixture(root: &Path, source: &str) -> PathBuf {
    write_file(root, "input.twee", source)
}

/// The `command.result` record of a structured import.
fn result(output: &Output) -> serde_json::Value {
    stdout(output)
        .lines()
        .map(|line| serde_json::from_str::<serde_json::Value>(line).expect("record"))
        .find(|record| record["event"] == "command.result")
        .expect("command.result record")
}

fn files_under(root: &Path) -> Vec<String> {
    let mut files = Vec::new();
    let mut folders = vec![root.to_owned()];
    while let Some(folder) = folders.pop() {
        for entry in fs::read_dir(folder).expect("folder") {
            let path = entry.expect("entry").path();
            if path.is_dir() {
                folders.push(path);
            } else {
                let relative = path.strip_prefix(root).expect("under root");
                files.push(relative.to_string_lossy().replace('\\', "/"));
            }
        }
    }
    files.sort();
    files
}

#[test]
fn a_preview_writes_nothing_and_shows_the_command_that_writes_the_project() {
    let temp = TempDir::new().expect("tempdir");
    fixture(temp.path(), ":: Start\nHello.\n");
    let preview =
        run(recite()
            .current_dir(temp.path())
            .args(["import", "input.twee", "--from", "twee"]));
    preview.assert_success();
    preview
        .assert_stderr_contains("input.twee becomes src/input.recite: 1 block, 1 line, 0 choices");
    preview.assert_stderr_contains("nothing written");
    assert_eq!(files_under(temp.path()), ["input.twee"]);

    let command = stderr(&preview)
        .lines()
        .find_map(|line| line.trim().strip_prefix("recite "))
        .expect("the command that writes")
        .to_owned();
    assert_eq!(command, "import input.twee --from twee --output input");
    run(recite().current_dir(temp.path()).args(command.split(' '))).assert_success();
    run(recite()
        .current_dir(temp.path().join("input"))
        .args(["project", "validate"]))
    .assert_success();
}

#[test]
fn files_imported_together_become_one_project_that_plays() {
    let temp = TempDir::new().expect("tempdir");
    let north = write_file(
        temp.path(),
        "story/north/dock.twee",
        ":: Start\nThe dock is quiet.\n[[Go down->The Cellar]]\n",
    );
    let south = write_file(
        temp.path(),
        "story/south/cellar.twee",
        ":: The Cellar\nIt smells of cold stone.\n",
    );
    let project = temp.path().join("dock");
    let output = run(recite()
        .arg("import")
        .arg(&north)
        .arg(&south)
        .args(["--from", "twee", "--output"])
        .arg(&project));
    output.assert_success();
    output.assert_stderr_contains("created a project in");
    assert_eq!(
        files_under(&project),
        [
            ".gitignore",
            "build/main.recitec",
            "original-names.toml",
            "recite.project.toml",
            "schema.json",
            "src/north/dock.recite",
            "src/south/cellar.recite",
        ]
    );
    assert_eq!(
        fs::read_to_string(project.join("original-names.toml")).expect("original names"),
        "format_version = 1\nfrom = \"twee\"\n\n[blocks]\nThe_Cellar = \"The Cellar\"\n"
    );
    let dock = fs::read_to_string(project.join("src/north/dock.recite")).expect("dock source");
    assert!(dock.starts_with(":: Start default\n"), "{dock}");
    assert!(
        dock.contains("-> src/south/cellar.recite::The_Cellar"),
        "{dock}"
    );
    run(recite().current_dir(&project).args(["project", "validate"])).assert_success();

    let choice = dock
        .lines()
        .find_map(|line| line.trim().strip_prefix("? @"))
        .expect("the choice's ID");
    let answers = write_file(
        temp.path(),
        "answers.toml",
        &format!("[dialogue]\nchoices = [\"{choice}\"]\n"),
    );
    run(recite()
        .arg("run")
        .arg(project.join("build/main.recitec"))
        .args(["--block", "Start", "--fixture"])
        .arg(answers))
    .assert_success()
    .assert_stdout_contains("It smells of cold stone.");
}

#[test]
fn generated_ids_do_not_depend_on_where_the_inputs_are() {
    let temp = TempDir::new().expect("tempdir");
    let sources = ["first", "second/nested"].map(|folder| {
        let root = temp.path().join(folder);
        fs::create_dir_all(&root).expect("folder");
        fixture(&root, ":: Start\nHello.\n:: Next\nAgain.\n")
    });
    let reports = sources.map(|input| {
        let output = run(recite().arg("import").arg(&input).args([
            "--from",
            "twee",
            "--format",
            "structured",
        ]));
        output.assert_success();
        result(&output)["data"]["report"]["files"].clone()
    });
    assert_eq!(reports[0], reports[1]);
}

#[test]
fn fresh_processes_import_and_build_the_same_project_identically() {
    // Each run is a new process with new std hasher keys and OS entropy, so
    // per-process randomness in generated IDs, ordering or output shows here.
    let temp = TempDir::new().expect("tempdir");
    let input = fixture(
        temp.path(),
        ":: Start\nHello.\n[[North]]\n[[South]]\n:: North\nCold.\n:: South\nWarm.\n",
    );
    let projects = ["first", "second"].map(|name| {
        let project = temp.path().join(name);
        run(recite()
            .arg("import")
            .arg(&input)
            .args(["--from", "twee", "--output"])
            .arg(&project))
        .assert_success();
        files_under(&project)
            .into_iter()
            .map(|file| fs::read(project.join(&file)).expect("project file"))
            .collect::<Vec<_>>()
    });
    assert_eq!(projects[0], projects[1]);
}

#[test]
fn an_incomplete_project_is_written_only_with_partial_acceptance() {
    let source = ":: Start\nHello.\n<<audio \"bell\" play>>\n";
    let temp = TempDir::new().expect("tempdir");
    let input = write_file(temp.path(), "input.twee", source);
    let destination = temp.path().join("converted");
    let refused = run(recite()
        .arg("import")
        .arg(&input)
        .args(["--from", "twee", "--output"])
        .arg(&destination));
    refused.assert_failure();
    refused.assert_stderr_contains("--accept-partial --output");
    assert!(!destination.exists());
    run(recite()
        .arg("import")
        .arg(&input)
        .args(["--from", "twee", "--accept-partial", "--output"])
        .arg(&destination))
    .assert_success();
    run(recite()
        .current_dir(&destination)
        .args(["project", "validate"]))
    .assert_success();
    assert_eq!(fs::read_to_string(&input).expect("original source"), source);
}

#[test]
fn hidden_ink_choices_make_a_preview_partial_and_require_acceptance() {
    let temp = TempDir::new().expect("tempdir");
    write_file(
        temp.path(),
        "input.ink",
        "VAR met = false\n+ {met} [Ask again] -> END\n+ [Leave] -> END\n",
    );
    let import = |args: &[&str]| {
        run(recite()
            .current_dir(temp.path())
            .args(["import", "input.ink"])
            .args(args))
    };

    let preview = import(&[]);
    preview.assert_success();
    preview.assert_stderr_contains("input.ink:2");
    preview.assert_stderr_contains("Recite shows its text as a locked option");
    preview.assert_stderr_contains("recite import input.ink --accept-partial --output input");

    let structured = import(&["--format", "structured"]);
    structured.assert_success();
    let preview = result(&structured);
    assert_eq!(preview["data"]["readiness"], "playable");
    let report = &preview["data"]["report"];
    assert_eq!(report["status"], "partial");
    let items = report["items"].as_array().expect("items");
    assert_eq!(items.len(), 1, "{report}");
    assert_eq!(items[0]["action"], "converted_with_loss");
    assert_eq!(items[0]["provenance"]["file"], "input.ink");
    assert_eq!(items[0]["provenance"]["record_key"], "2");
    assert!(items[0]["diagnostic"].to_string().contains("locked option"));

    let refused = import(&["--output", "input"]);
    refused.assert_failure();
    refused.assert_stderr_contains("--accept-partial --output");
    assert_eq!(files_under(temp.path()), ["input.ink"]);
    import(&["--accept-partial", "--output", "input"]).assert_success();
    let source = fs::read_to_string(temp.path().join("input/src/input.recite")).expect("source");
    assert!(source.contains("? requires=(met())"), "{source}");
}

#[test]
fn a_written_project_is_never_written_over() {
    let temp = TempDir::new().expect("tempdir");
    let input = fixture(
        temp.path(),
        ":: Start\nHello.\n:: Unsafe\n<<if $flag>>\nSecret.\n",
    );
    let destination = temp.path().join("converted");
    let import = || {
        let mut command = recite();
        command
            .arg("import")
            .arg(&input)
            .args(["--from", "twee", "--accept-partial", "--output"])
            .arg(&destination);
        command
    };
    run(&mut import()).assert_success();
    let source = destination.join("src/input.recite");
    let before = fs::read(&source).expect("source");
    run(&mut import()).assert_failure();
    assert_eq!(fs::read(&source).expect("source"), before);
}

#[test]
fn an_invalid_import_is_reported_but_never_written() {
    let temp = TempDir::new().expect("tempdir");
    let record = r#"[{"node":"start","text":"Leave","next":"Missing"}]"#;
    let input = write_file(temp.path(), "input.json", record);
    let mapping = r#"{"block":"node","text":"text","target":"next"}"#;
    let mapping = write_file(temp.path(), "mapping.json", mapping);
    let destination = temp.path().join("converted");
    let import = |options: &[&str]| {
        run(recite()
            .arg("import")
            .arg(&input)
            .arg("--mapping")
            .arg(&mapping)
            .args(options)
            .args(["--accept-partial", "--output"])
            .arg(&destination))
    };
    let human = import(&[]);
    human.assert_failure();
    human.assert_stderr_contains("unknown block reference `Missing`");
    human.assert_stderr_contains("nothing can be written");
    assert!(!destination.exists());

    let structured = import(&["--format", "structured"]);
    structured.assert_failure();
    let result = result(&structured);
    assert_eq!(result["status"], "content_diagnostics");
    assert_eq!(result["data"]["report"]["status"], "invalid");
    assert_ne!(
        result["data"]["report"]["native_diagnostics"],
        serde_json::json!([])
    );
    assert!(!destination.exists());
}

#[cfg(unix)]
#[test]
fn output_symlink_is_rejected_without_touching_its_target() {
    let temp = TempDir::new().expect("tempdir");
    let input = fixture(temp.path(), ":: Start\nHello.\n");
    let destination = temp.path().join("output");
    unix_fs::symlink(temp.path(), &destination).expect("symlink");
    run(recite()
        .arg("import")
        .arg(&input)
        .args(["--from", "twee", "--output"])
        .arg(&destination))
    .assert_failure();
    assert!(!temp.path().join("recite.project.toml").exists());
}

#[test]
fn unknown_speakers_are_written_only_with_partial_acceptance_and_listed_once() {
    let temp = TempDir::new().expect("tempdir");
    let input = write_file(
        temp.path(),
        "input.json",
        r#"[{"node":"start","text":"Hello.","speaker":"operatr"},
            {"node":"start","text":"Again.","speaker":"operatr"}]"#,
    );
    let mapping = write_file(
        temp.path(),
        "mapping.json",
        r#"{"block":"node","text":"text","speaker":"speaker"}"#,
    );
    let schema = write_file(
        temp.path(),
        "schema.json",
        r#"{"schema_version":1,"speakers":{"operator":{"display_name":"Operator"}}}"#,
    );
    let import = || {
        let mut command = recite();
        command
            .arg("import")
            .arg(&input)
            .args(["--from", "json", "--mapping"])
            .arg(&mapping)
            .arg("--schema")
            .arg(&schema);
        command
    };
    let inspected = run(import().args(["--format", "structured"]));
    inspected.assert_success();
    let preview = result(&inspected);
    assert_eq!(preview["data"]["readiness"], "needs_repair");
    assert_eq!(preview["data"]["project"], serde_json::Value::Null);
    let report = &preview["data"]["report"];
    assert_eq!(report["status"], "partial");
    let speakers = report["items"]
        .as_array()
        .expect("items")
        .iter()
        .filter(|item| item["construct"] == "speaker")
        .collect::<Vec<_>>();
    assert_eq!(speakers.len(), 1, "one item per speaker");
    assert_eq!(speakers[0]["action"], "unresolved");

    let destination = temp.path().join("converted");
    run(import().arg("--output").arg(&destination))
        .assert_failure()
        .assert_stderr_contains("sources need repair");
    let refused = run(import()
        .args(["--format", "structured", "--output"])
        .arg(&destination));
    refused.assert_failure();
    let refusal = result(&refused);
    assert_eq!(refusal["data"]["readiness"], "needs_repair");
    assert_eq!(&refusal["data"]["report"], report);
    assert!(refusal["data"].get("project").is_none());
    assert!(!destination.exists());

    let written = run(import()
        .args(["--format", "structured", "--accept-partial", "--output"])
        .arg(&destination));
    written.assert_success();
    let write = result(&written);
    assert_eq!(write["data"]["readiness"], "needs_repair");
    assert_eq!(&write["data"]["report"], report);
    assert_eq!(
        write["data"]["project"]["value"],
        destination.to_str().unwrap()
    );

    let human = run(import()
        .args(["--accept-partial", "--output"])
        .arg(temp.path().join("human")));
    human.assert_success();
    human.assert_stderr_contains("recite project validate");
    human.assert_stderr_not_contains("recite play");
    assert!(
        fs::read_to_string(destination.join("src/input.recite"))
            .expect("source")
            .contains("speaker=operatr")
    );
    assert_eq!(
        fs::read(destination.join("schema.json")).expect("copied schema"),
        fs::read(&schema).expect("schema")
    );
    let manifest = fs::read_to_string(destination.join("recite.project.toml")).expect("manifest");
    assert!(
        manifest.contains("[project]\nschema = \"schema.json\""),
        "{manifest}"
    );
    assert!(
        !destination.join("build").exists(),
        "an undeclared speaker stops the build"
    );
}

#[test]
fn inputs_that_would_share_a_project_path_are_refused() {
    let temp = TempDir::new().expect("tempdir");
    let twee = write_file(temp.path(), "scene.twee", ":: Start\nHello.\n");
    let tw = write_file(temp.path(), "scene.tw", ":: Next\nAgain.\n");
    run(recite()
        .arg("import")
        .arg(&twee)
        .arg(&tw)
        .args(["--from", "twee"]))
    .assert_failure()
    .assert_stderr_contains("would both become src/scene.recite");
}

#[test]
fn the_extension_names_the_format_and_the_write_command_leaves_it_out() {
    let temp = TempDir::new().expect("tempdir");
    let input = fixture(temp.path(), ":: Start\nHello.\n");
    let preview = run(recite().current_dir(temp.path()).arg("import").arg(&input));
    preview
        .assert_success()
        .assert_stderr_contains("to write the project, run:");
    preview.assert_stderr_not_contains("--from");

    let yarn = write_file(temp.path(), "other.yarn", "title: Next\n---\nAgain.\n===\n");
    run(recite().arg("import").arg(&input).arg(&yarn))
        .assert_failure()
        .assert_stderr_contains("were written for different tools");
    let notes = write_file(temp.path(), "notes.txt", "Hello.\n");
    run(recite().arg("import").arg(&notes))
        .assert_failure()
        .assert_stderr_contains("add --from");
}

#[test]
fn without_inputs_or_a_terminal_import_says_how_to_start() {
    let temp = TempDir::new().expect("tempdir");
    run(recite().current_dir(temp.path()).arg("import"))
        .assert_failure()
        .assert_stderr_contains("run recite import in a terminal to be guided");
    let structured =
        run(recite()
            .current_dir(temp.path())
            .args(["import", "--format", "structured"]));
    structured.assert_failure();
    assert!(
        stdout(&structured).contains(r#""code":"import_inputs_missing""#),
        "{}",
        stdout(&structured)
    );
}
