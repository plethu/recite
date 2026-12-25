#![cfg(test)]
//! `recite export --format json`.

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
