#![cfg(test)]
//! `recite export --format json`, and `recite import` of what it writes.

use serde_json::{Value, json};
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
    "block = \"road\"\n",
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

#[test]
fn a_project_is_written_as_one_json_file() {
    let temp = TempDir::new().expect("tempdir");
    let root = temp.path().join("mill");
    write_file(&root, "recite.project.toml", MANIFEST);
    write_file(
        &root,
        "src/road.recite",
        ":: road default speaker=hale\n> @shut\n  The mill road's shut.\n",
    );
    write_file(&root, "locales/fr.po", CATALOG);
    let mut command = recite();
    command
        .current_dir(temp.path())
        .args(["export", "mill", "--format", "json", "--output", "out"]);
    let output = run(&mut command);
    output.assert_success();
    let summary = stderr(&output);
    assert!(
        summary.contains("src/road.recite becomes mill.json"),
        "{summary}"
    );

    let written = std::fs::read_to_string(temp.path().join("out/mill.json")).expect("export");
    let document: Value = serde_json::from_str(&written).expect("JSON");
    assert_eq!(
        document["scenes"],
        json!([{ "id": "mill", "block": "road", "participants": ["hale"] }])
    );
    let line = &document["files"][0]["blocks"][0]["statements"][0];
    assert_eq!(
        line,
        &json!({
            "type": "line",
            "id": "shut",
            "speaker": "hale",
            "text": "The mill road's shut."
        })
    );
    let translations = &document["translations"][0];
    assert_eq!(translations["language"], "fr");
    assert_eq!(
        translations["texts"]["shut"],
        json!(["La route du moulin est fermée."])
    );
}

#[test]
fn an_exported_project_can_be_imported_and_exported_again() {
    let temp = TempDir::new().expect("tempdir");
    let root = temp.path().join("mill");
    let manifest = concat!(
        "format_version = 1\n\n",
        "[project]\nschema = \"schema.json\"\n\n",
        "[discovery]\ncatalogs = [\"locales/*.po\"]\n\n",
        "[prose]\nlanguage = \"en-GB\"\n\n",
        "[[scenes]]\nid = \"mill\"\ntitle = \"The mill\"\nasset = \"build/a.recitec\"\n",
        "block = \"road\"\nparticipants = [\"hale\"]\n\n",
        "[[scenes]]\nid = \"act 2/weir\"\nasset = \"build/b.recitec\"\n",
        "block = \"weir\"\nparticipants = [\"hale\", \"orla\"]\n",
    );
    write_file(&root, "recite.project.toml", manifest);
    write_file(
        &root,
        "schema.json",
        r#"{ "schema_version": 1, "speakers": { "hale": {}, "orla": {} } }"#,
    );
    write_file(
        &root,
        "src/road.recite",
        ":: road default speaker=hale\n> @shut\n  The mill road's shut.\n-> src/weir.recite::weir\n",
    );
    write_file(
        &root,
        "src/weir.recite",
        "# Dusk.\n:: weir speaker=orla\n> @late\n  You're late.\n",
    );
    write_file(&root, "locales/fr.po", CATALOG);

    let run_in = |args: &[&str]| {
        let mut command = recite();
        command.current_dir(temp.path()).args(args);
        let output = run(&mut command);
        output.assert_success();
        stderr(&output)
    };
    run_in(&["export", "mill", "--format", "json", "--output", "out"]);
    let preview = run_in(&["import", "out/mill.json"]);
    assert!(preview.contains("becomes src/weir.recite"), "{preview}");
    run_in(&["import", "out/mill.json", "--output", "back"]);
    run_in(&["validate", "back"]);
    let written = std::fs::read_to_string(temp.path().join("back/recite.project.toml"));
    let written = written.expect("manifest");
    for expected in [
        "language = \"en-GB\"",
        "title = \"The mill\"",
        "asset = \"build/act_2_weir.recitec\"",
    ] {
        assert!(written.contains(expected), "{written}");
    }

    std::fs::rename(temp.path().join("mill"), temp.path().join("old")).expect("moved");
    std::fs::rename(temp.path().join("back"), temp.path().join("mill")).expect("moved");
    run_in(&["export", "mill", "--format", "json", "--output", "again"]);
    let read = |path: &str| std::fs::read_to_string(temp.path().join(path)).expect("export");
    assert_eq!(read("again/mill.json"), read("out/mill.json"));
}
