#![cfg(test)]
//! `recite export --to yarn`.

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
        .args(["export", "mill", "--to", "yarn"])
        .args(args);
    run(&mut command)
}

#[test]
fn a_preview_writes_nothing_and_gives_the_command_that_does() {
    let temp = workspace("road");
    let output = export(temp.path(), &[]);
    output.assert_success().assert_stdout("");
    let shown = stderr(&output);
    assert!(
        shown.contains("src/main.recite becomes main.yarn: 1 block, 1 line, 0 choices"),
        "{shown}"
    );
    assert!(shown.contains("scenes start at: road"), "{shown}");
    assert!(
        shown.ends_with("  recite export mill --to yarn --output mill-yarn\n"),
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
        shown.contains("recite export mill --to yarn --accept-partial --output out"),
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
        shown.contains("--locale only works with --to script"),
        "{shown}"
    );

    let mut script = recite();
    script.current_dir(temp.path()).args([
        "export",
        "mill",
        "--to",
        "script",
        "--output",
        "mill.md",
        "--accept-partial",
    ]);
    let script = run(&mut script);
    script.assert_failure();
    let shown = stderr(&script);
    assert!(
        shown.contains("--accept-partial only works with --to ink, json, twee or yarn"),
        "{shown}"
    );
}

#[test]
fn structured_preview_uses_a_separate_target_and_report_format() {
    let temp = workspace("road");
    let output = run(recite().current_dir(temp.path()).args([
        "export",
        "mill",
        "--to",
        "yarn",
        "--format",
        "structured",
    ]));
    output.assert_success();
    output.assert_stderr("");
    let records = records(&output);
    assert_eq!(records.len(), 2);
    assert_eq!(records[0]["event"], "command.started");
    assert_eq!(records[1]["event"], "command.result");
    assert_eq!(records[1]["command"], "export");
    assert_eq!(records[1]["status"], "success");
    let data = &records[1]["data"];
    assert_eq!(data["target"], "yarn");
    assert_eq!(data["outcome"], "previewed");
    assert_eq!(data["suggested_output"]["value"], "mill-yarn");
    assert_eq!(data["report"]["format_version"], 1);
    assert_eq!(data["report"]["starts"], serde_json::json!(["road"]));
    let files = data["report"]["files"].as_array().expect("planned files");
    let dialogue = files
        .iter()
        .find(|file| file["path"] == "main.yarn")
        .expect("dialogue");
    assert_eq!(
        dialogue["origins"],
        serde_json::json!([
            {"path": "src/main.recite", "blocks": 1, "lines": 1, "choices": 0}
        ])
    );
    assert!(dialogue.get("contents").is_none());
    assert!(!temp.path().join("mill-yarn").exists());
}

#[test]
fn missing_target_is_actionable_without_a_terminal() {
    let output = run(recite().args(["export"]));
    output.assert_exit_code(1);
    output.assert_stdout("");
    assert!(stderr(&output).contains("recite export --to yarn"));

    let output = run(recite().args(["export", "--format", "structured"]));
    output.assert_exit_code(1);
    output.assert_stderr("");
    let result = &records(&output)[1];
    assert_eq!(result["event"], "command.error");
    assert_eq!(result["error"]["code"], "export_target_missing");
}

#[test]
fn structured_partial_write_retains_options_and_locates_changes() {
    let temp = workspace("mill.road");
    std::fs::rename(temp.path().join("mill"), temp.path().join("old mill")).expect("rename");
    let mut command = recite();
    command.current_dir(temp.path()).args([
        "export",
        "old mill",
        "--to",
        "yarn",
        "--game",
        "unity",
        "--format",
        "structured",
        "--invocation-id",
        "try yarn",
        "--output",
        "new mill",
    ]);
    let output = run(&mut command);
    output.assert_exit_code(1);
    output.assert_stderr("");
    let records = records(&output);
    assert_eq!(records[0]["invocation_id"], "try yarn");
    assert_eq!(records[1]["invocation_id"], "try yarn");
    assert_eq!(records[1]["status"], "content_diagnostics");
    let data = &records[1]["data"];
    assert_eq!(data["outcome"], "awaiting_acceptance");
    assert_eq!(data["report"]["items"][0]["issue"], "changed");
    let diagnostic = &data["report"]["items"][0]["diagnostic"];
    assert_eq!(diagnostic["code"], "RECITE_EXPORT001");
    assert_eq!(diagnostic["span"]["file"], "src/main.recite");
    assert_eq!(
        data["write_command"],
        r#"recite export "old mill" --to yarn --game unity --format structured --invocation-id="try yarn" --accept-partial --output "new mill""#
    );
    assert!(!temp.path().join("new mill").exists());

    command.arg("--accept-partial");
    let written = run(&mut command);
    written.assert_success().assert_stderr("");
    let written_records = support::records(&written);
    assert_eq!(written_records[1]["data"]["outcome"], "written");
    let digest = data["report"]["content_digest"].as_str().expect("digest");
    assert_eq!(digest.len(), 64);
    assert_eq!(
        written_records[1]["data"]["report"]["content_digest"],
        digest
    );
    assert_eq!(written_records[1]["data"]["project"]["value"], "new mill");

    let yarn = temp.path().join("new mill/main.yarn");
    std::fs::write(&yarn, "existing contents").expect("existing contents");
    let refused = run(&mut command);
    refused.assert_exit_code(1);
    refused.assert_stderr("");
    assert_eq!(support::records(&refused)[1]["event"], "command.error");
    assert_eq!(
        std::fs::read_to_string(yarn).expect("kept file"),
        "existing contents"
    );
}

#[test]
fn structured_export_reports_source_errors_before_writing() {
    let temp = workspace("road");
    write_file(
        &temp.path().join("mill"),
        "src/main.recite",
        ":: road default\n-> missing_destination\n",
    );
    let output = export(temp.path(), &["--format", "structured", "--output", "out"]);
    output.assert_exit_code(1);
    output.assert_stderr("");
    let records = records(&output);
    assert_eq!(records[1]["status"], "content_diagnostics");
    let diagnostics = records[1]["data"]["diagnostics"]
        .as_array()
        .expect("diagnostics");
    assert!(
        diagnostics
            .iter()
            .any(|diagnostic| diagnostic["span"]["file"] == "src/main.recite")
    );
    assert!(!temp.path().join("out").exists());
}

#[test]
fn structured_export_points_at_the_malformed_original_names_file() {
    let temp = workspace("road");
    write_file(temp.path(), "mill/original-names.toml", "bad = [");
    let output = export(temp.path(), &["--format", "structured", "--output", "out"]);
    output.assert_exit_code(1);
    let records = records(&output);
    let path = records[1]["error"]["path"]["value"].as_str().expect("path");
    assert!(
        Path::new(path).ends_with("mill/original-names.toml"),
        "{path}"
    );
    assert!(!temp.path().join("out").exists());
}
