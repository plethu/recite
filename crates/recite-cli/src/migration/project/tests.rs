use std::fs;

use super::*;
use crate::migration::{ImportArgs, Outcome, import_with_consent, schema};

#[test]
fn writes_captured_source_and_schema_after_partial_consent() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    let input = root.join("data.json");
    let mapping = root.join("mapping.json");
    let schema_path = root.join("schema.json");
    let output = root.join("project");
    let schema_text = "\u{feff}{\r\n  \"schema_version\": 1, \"speakers\": {\"operator\":{\"display_name\":\"Operator\"}}\r\n}\r\n";
    fs::write(
        &input,
        r#"[{"node":"start","text":"Before approval.","speaker":"operatr"}]"#,
    )
    .unwrap();
    fs::write(
        &mapping,
        r#"{"block":"node","text":"text","speaker":"speaker"}"#,
    )
    .unwrap();
    fs::write(&schema_path, schema_text).unwrap();
    let (bytes, loaded) = schema::capture(&schema_path).unwrap();
    let (model, _) = loaded.into_result().unwrap();
    let schema = CapturedSchema::new(model, bytes);
    let args = ImportArgs {
        inputs: vec![input.clone()],
        from: None,
        mapping: Some(mapping.clone()),
        schema: Some(schema_path.clone()),
        game: None,
        output: Some(output.clone()),
        guide_root: None,
        check: None,
        accept_partial: false,
        format: crate::args::OutputFormat::Human,
        invocation_id: None,
    };

    let imported = import_with_consent(&args, Some(&schema), |_, _, readiness| {
        assert_eq!(readiness, Readiness::NeedsRepair);
        assert!(!output.exists());
        fs::write(input, "changed").unwrap();
        fs::remove_file(mapping).unwrap();
        fs::remove_file(schema_path).unwrap();
        Ok(true)
    })
    .unwrap();

    let Outcome::Written(written) = imported.outcome else {
        panic!("expected the approved project");
    };
    assert!(matches!(written.readiness, Readiness::NeedsRepair));
    assert_eq!(
        fs::read(output.join(SCHEMA)).unwrap(),
        schema_text.as_bytes()
    );
    assert!(
        fs::read_to_string(output.join("src/data.recite"))
            .unwrap()
            .contains("Before approval.")
    );
}
