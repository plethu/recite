#![cfg(test)]
//! Each scene asset carries the full imported dialogue under its own identity.
use std::fs;

use recite_compiler::compile::{CompileInput, CompileOptions, CompileRequest};
use recite_core::schema::load_schema_manifest_str;
use serde_json::json;
use tempfile::TempDir;

use crate::support::{OutputExt, recite, run, write_file};

#[test]
fn import_encodes_each_scene_as_an_independent_compile_would() {
    let temp = TempDir::new().expect("tempdir");
    let root = temp.path();
    let interchange = json!({
        "format": "recite-dialogue",
        "format_version": 1,
        "name": "Harbour",
        "language": "en",
        "schema": {"schema_version": 1, "speakers": {"radio": {}}},
        "translations": [{"language": "fr", "texts": {"tide": ["La marée monte."]}}],
        "scenes": [
            {"id": "quay / radio", "block": "quay"},
            {"id": "quay _ radio", "block": "sea"}
        ],
        "files": [
            {"path": "src/quay.recite", "blocks": [{
                "id": "quay",
                "default": true,
                "statements": [
                    {"type": "line", "id": "tide", "speaker": "radio", "text": "The tide is rising."},
                    {"type": "jump", "target": "sea"}
                ]
            }]},
            {"path": "src/sea.recite", "blocks": [{
                "id": "sea",
                "statements": [{"type": "line", "id": "waves", "text": "Waves break."}]
            }]}
        ]
    });
    write_file(root, "harbour.json", &interchange.to_string());
    let output =
        run(recite()
            .current_dir(root)
            .args(["import", "harbour.json", "--output", "harbour"]));
    output.assert_success();

    let project = root.join("harbour");
    let schema = fs::read_to_string(project.join("schema.json")).expect("published schema");
    let (schema, _) = load_schema_manifest_str("schema.json", &schema)
        .into_result()
        .expect("valid schema");
    let sources = ["src/quay.recite", "src/sea.recite"]
        .map(|path| (path, fs::read_to_string(project.join(path)).expect(path)));
    let manifest = fs::read_to_string(project.join("recite.project.toml")).expect("manifest");
    for path in ["build/quay___radio.recitec", "build/quay___radio_2.recitec"] {
        assert!(manifest.contains(&format!("asset = \"{path}\"")));
        let options =
            CompileOptions::for_asset(path, schema.canonical_fingerprint()).expect("asset options");
        let inputs = sources
            .iter()
            .map(|(path, text)| CompileInput::new(*path, text));
        let expected = CompileRequest::new(inputs, options, Some(&schema))
            .messagepack()
            .expect("independent compile")
            .messagepack
            .expect("compiled bytes");
        assert_eq!(fs::read(project.join(path)).expect(path), expected);
    }
    let catalog =
        fs::read_to_string(project.join("locales/fr.po")).expect("published translations");
    assert!(
        catalog.contains(
            "msgctxt \"tide\"\nmsgid \"The tide is rising.\"\nmsgstr \"La marée monte.\""
        )
    );
}
