#![cfg(test)]
//! What the commands do with a schema that loads with a warning.

use std::path::Path;

use tempfile::TempDir;

use crate::support;
use support::*;

const SCHEMA: &str = r#"{
  "schema_version": 1,
  "types": {"mood": {"kind": "enum", "values": ["calm", "très-bien!"]}},
  "speakers": {"mara": {}},
  "conditions": {"mood": {"params": [], "returns": "enum:mood"}}
}"#;

const SCENE: &str = "\
:: start default
:match mood()
  :case calm
    -> END
  :case très-bien!
    -> END
";

const MANIFEST: &str = "\
format_version = 1

[project]
schema = \"schema.json\"

[[scenes]]
id = \"start\"
asset = \"build/start.recitec\"
block = \"start\"
participants = [\"mara\"]
";

fn project() -> TempDir {
    let temp = TempDir::new().expect("tempdir");
    std::fs::create_dir(temp.path().join("src")).expect("source folder");
    write_file(temp.path(), "recite.project.toml", MANIFEST);
    write_file(temp.path(), "schema.json", SCHEMA);
    write_recite(&temp.path().join("src"), "start.recite", SCENE);
    temp
}

fn warnings(root: &Path, arguments: &[&str]) -> usize {
    let output = run(recite().current_dir(root).args(arguments));
    output.assert_success();
    let shown = String::from_utf8_lossy(&output.stderr).into_owned();
    shown.matches("warning[RECITE_VALIDATE061]").count()
}

#[test]
fn a_schema_warning_is_shown_and_stops_nothing() {
    let temp = project();
    for (arguments, shown) in [
        (&["compile"][..], 2),
        (&["project", "validate"], 2),
        (&["validate", "src", "--schema", "schema.json"], 2),
        (
            &[
                "compile",
                "src",
                "--schema",
                "schema.json",
                "--output",
                "a.recitec",
            ],
            2,
        ),
        (&["schema", "inspect", "schema.json"], 1),
        (
            &[
                "schema",
                "export",
                "--schema",
                "schema.json",
                "--output",
                "exported.json",
            ],
            1,
        ),
    ] {
        assert_eq!(warnings(temp.path(), arguments), shown, "{arguments:?}");
    }
}

#[test]
fn structured_output_has_the_schema_warning_too() {
    let temp = project();
    for arguments in [
        &["validate", "src"][..],
        &["compile", "src", "--output", "a.recitec"],
        &["extract", "src"],
    ] {
        let output = run(recite().current_dir(temp.path()).args(arguments).args([
            "--schema",
            "schema.json",
            "--format",
            "structured",
        ]));
        output.assert_success().assert_stderr("");
        let records = records(&output);
        let result = records.last().expect("result record");
        assert_eq!(result["status"], "success", "{result}");
        assert_eq!(
            result.to_string().matches("\"RECITE_VALIDATE061\"").count(),
            2,
            "{arguments:?}: {result}"
        );
    }
}

#[test]
fn commands_that_read_a_whole_project_show_its_schema_warning_too() {
    let temp = project();
    for (arguments, shown) in [
        // These compile the dialogue, which uses the name.
        (&["export", "--to", "script"][..], 2),
        (&["export", "--to", "json"], 2),
        (&["stats"], 2),
        (&["catalog", "status"], 2),
        (&["recording", "status"], 2),
        (&["project", "upgrade", "--dry-run"], 1),
    ] {
        assert_eq!(warnings(temp.path(), arguments), shown, "{arguments:?}");
    }
    let json = ["stats", "--format", "json"];
    let output = run(recite().current_dir(temp.path()).args(json));
    serde_json::from_slice::<serde_json::Value>(&output.stdout).expect("only JSON on stdout");
}

#[test]
fn a_script_leaves_scene_errors_to_validation() {
    let temp = project();
    let unknown = MANIFEST.replace("block = \"start\"", "block = \"gone\"");
    write_file(temp.path(), "recite.project.toml", &unknown);
    let validate = ["project", "validate"];
    let output = run(recite().current_dir(temp.path()).args(validate));
    assert!(!output.status.success());

    let output = run(recite()
        .current_dir(temp.path())
        .args(["export", "--to", "script"]));
    output.assert_success();
    let shown = String::from_utf8_lossy(&output.stderr);
    assert!(!shown.contains("error["), "{shown}");
}
