use std::collections::BTreeMap;

use recite_core::{
    ast::InterpolationType,
    schema::{
        InputDefinition, ProjectSchema, export_schema_manifest_json, load_schema_manifest_str,
        load_schema_source_str,
    },
};

const STANDALONE: &str =
    "schema_version = 1\n\n[producer]\nid = \"standalone\"\nkind = \"standalone\"\n";

fn load_toml(inputs: &str) -> (Option<ProjectSchema>, Vec<(String, u32, u32)>) {
    let report = load_schema_source_str("schema.toml", &format!("{STANDALONE}\n{inputs}"));
    let diagnostics = report
        .diagnostics
        .iter()
        .map(|diagnostic| {
            let presentation = diagnostic.presentation.as_ref().expect("presentation");
            (
                presentation.id().as_str().to_owned(),
                diagnostic.span.start.line(),
                diagnostic.span.start.column(),
            )
        })
        .collect();
    (
        report.source.map(|source| source.schema().clone()),
        diagnostics,
    )
}

#[test]
fn inputs_load_with_their_types_from_toml() {
    let (schema, diagnostics) = load_toml(concat!(
        "[inputs]\n",
        "name = { type = \"string\" }\n",
        "gold = { type = \"int\" }\n",
        "rate = { type = \"float\" }\n",
        "met = { type = \"bool\" }\n",
    ));
    assert_eq!(diagnostics, []);
    assert_eq!(
        schema.expect("schema").inputs,
        BTreeMap::from([
            (
                "gold".to_owned(),
                InputDefinition::new(InterpolationType::Integer)
            ),
            (
                "met".to_owned(),
                InputDefinition::new(InterpolationType::Boolean)
            ),
            (
                "name".to_owned(),
                InputDefinition::new(InterpolationType::String)
            ),
            (
                "rate".to_owned(),
                InputDefinition::new(InterpolationType::Float)
            ),
        ])
    );
}

#[test]
fn an_input_takes_a_placeholder_name() {
    let (_, diagnostics) = load_toml("[inputs]\nGold = { type = \"int\" }\n");
    assert_eq!(
        diagnostics,
        [("diagnostic-schema-001-input-name".to_owned(), 8, 1)]
    );
}

#[test]
fn an_input_is_a_string_int_float_or_bool() {
    let (_, diagnostics) = load_toml("[inputs]\ngold = { type = \"speaker\" }\n");
    assert_eq!(
        diagnostics,
        [("diagnostic-schema-004-invalid-input-type".to_owned(), 8, 17)]
    );
}

#[test]
fn a_schema_without_inputs_keeps_its_fingerprint() {
    let (without, _) = load_toml("");
    let (empty, _) = load_toml("[inputs]\n");
    let (with, _) = load_toml("[inputs]\ngold = { type = \"int\" }\n");
    let (retyped, _) = load_toml("[inputs]\ngold = { type = \"float\" }\n");
    let fingerprint =
        |schema: Option<ProjectSchema>| schema.expect("schema").canonical_fingerprint();
    let without = fingerprint(without);
    assert_eq!(without, ProjectSchema::empty_v1().canonical_fingerprint());
    assert_eq!(fingerprint(empty), without);
    let with = fingerprint(with);
    assert_ne!(with, without);
    assert_ne!(fingerprint(retyped), with);
}

#[test]
fn inputs_round_trip_through_the_exported_manifest() {
    let mut schema = ProjectSchema::empty_v1();
    schema.inputs.insert(
        "gold".to_owned(),
        InputDefinition::new(InterpolationType::Integer),
    );
    let json = export_schema_manifest_json(&schema).expect("valid host schema");
    let manifest: serde_json::Value = serde_json::from_str(&json).expect("JSON manifest");
    assert_eq!(
        manifest["inputs"],
        serde_json::json!({ "gold": { "type": "int" } })
    );
    assert_eq!(
        load_schema_manifest_str("host.json", &json).schema,
        Some(schema)
    );

    let without = export_schema_manifest_json(&ProjectSchema::empty_v1()).expect("export");
    let without: serde_json::Value = serde_json::from_str(&without).expect("JSON manifest");
    assert_eq!(without.get("inputs"), None);
}

#[test]
fn the_inputs_fixture_loads_as_json() {
    let report = load_schema_manifest_str(
        "inputs_manifest.json",
        include_str!("../../../../fixtures/schema/valid/inputs_manifest.json"),
    );
    assert_eq!(report.diagnostics, []);
    assert_eq!(report.schema.expect("schema").inputs.len(), 4);
}

#[test]
fn inputs_load_from_tables_with_spans_on_their_fields() {
    let (schema, diagnostics) = load_toml("[inputs.gold]\ntype = \"int\"\n");
    assert_eq!(diagnostics, []);
    assert_eq!(
        schema.expect("schema").inputs["gold"],
        InputDefinition::new(InterpolationType::Integer)
    );

    let (_, diagnostics) =
        load_toml("[inputs.gold]\ntype = \"text\"\n\n[inputs.Name]\ntype = \"string\"\n");
    assert_eq!(
        diagnostics,
        [
            ("diagnostic-schema-004-invalid-input-type".to_owned(), 8, 8),
            ("diagnostic-schema-001-input-name".to_owned(), 10, 9),
        ]
    );
}
