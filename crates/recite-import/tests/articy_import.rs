#![cfg(test)]

use recite_core::DiagnosticArgumentValue;
use recite_import::{
    Action, ImportFile, ImportReport, ImportRequest, ImportStatus, Location, OriginalNames,
    SourceFamily, articy_dependencies, import,
};
use serde_json::{Value, json};

const MANIFEST: &str = include_str!("../../../fixtures/import/articy/manifest.json");
const OBJECTS: &str = include_str!("../../../fixtures/import/articy/objects.json");
const TEXTS: &str = include_str!("../../../fixtures/import/articy/texts.json");
const TYPES: &str = include_str!("../../../fixtures/import/articy/types.json");

fn objects() -> Value {
    serde_json::from_str(OBJECTS).expect("objects fixture")
}

fn inspect(objects: &Value, types: &str, texts: &str) -> ImportReport {
    let objects = objects.to_string();
    let files = [
        ImportFile::new("manifest.json", "src/story.recite", MANIFEST),
        ImportFile::new("types.json", "", types),
        ImportFile::new("objects.json", "", &objects),
        ImportFile::new("texts.json", "", texts),
    ];
    import(&ImportRequest::new(SourceFamily::Articy, &files)).expect("import report")
}

fn finding(report: &ImportReport, file: &str, pointer: &str, action: Action, message: &str) {
    assert!(
        report.items.iter().any(|item| {
            item.provenance.file == file
                && item.provenance.location
                    == (Location::Json {
                        pointer: pointer.to_owned(),
                    })
                && item.action == action
                && matches!(item.diagnostic.presentation.arguments().get("detail"), Some(DiagnosticArgumentValue::String(detail)) if detail.contains(message))
        }),
        "{file}{pointer} {message}\n{:#?}",
        report.items
    );
}

#[test]
fn articy_import_handles_visible_cycles_without_expanding_them() {
    let mut graph = objects();
    graph["Objects"][0]["Properties"]["OutputPins"] = json!([{
        "Id": "again", "Owner": "done", "Text": "",
        "Connections": [{"Target": "0x0100000100000002", "TargetPin": "first_in"}]
    }]);
    let report = inspect(&graph, TYPES, TEXTS);
    assert_eq!(report.status, ImportStatus::Complete, "{report:#?}");
    let generated = &report.files[0];
    let names = OriginalNames::from(&report);
    let first = generated
        .mappings
        .iter()
        .find(|mapping| {
            mapping.construct == "block"
                && names.block(&mapping.generated_id) == "0x0100000100000002"
        })
        .expect("first line's block");
    assert!(
        generated
            .source
            .contains(&format!("-> {}\n", first.generated_id))
    );
    assert_eq!(generated.count("block"), 6);
    assert_eq!(generated.count("line"), 2);
}

#[test]
fn articy_import_keeps_case_distinct_ids_after_stable_id_normalisation() {
    let graph = OBJECTS
        .replace("0x0100000100000002", "letter")
        .replace("done", "LETTER");
    let graph = serde_json::from_str(&graph).expect("fixture with a normalisation collision");
    let report = inspect(&graph, TYPES, TEXTS);
    assert_eq!(report.status, ImportStatus::Complete, "{report:#?}");
    let lines = report.files[0]
        .mappings
        .iter()
        .filter(|m| m.construct == "line")
        .collect::<Vec<_>>();
    assert_ne!(lines[0].generated_id, lines[1].generated_id);
    let names = OriginalNames::from(&report);
    assert_eq!(names.id(&lines[0].generated_id), "LETTER");
    assert_eq!(names.id(&lines[1].generated_id), "letter");
}

#[test]
fn articy_import_rejects_pin_owner_and_target_mismatches() {
    let mut graph = objects();
    graph["Objects"][0]["Properties"]["InputPins"][0]["Owner"] = json!("junction");
    graph["Objects"][5]["Properties"]["TargetPin"] = json!("junction_in");
    let report = inspect(&graph, TYPES, TEXTS);
    assert_eq!(report.status, ImportStatus::Invalid);
    finding(
        &report,
        "objects.json",
        "/Objects/0/Properties/InputPins/0/Owner",
        Action::Rejected,
        "Pin owner",
    );
    finding(
        &report,
        "objects.json",
        "/Objects/5/Properties/TargetPin",
        Action::Rejected,
        "does not resolve",
    );
}

#[test]
fn articy_import_rejects_duplicate_object_ids_and_missing_base_text() {
    let mut graph = objects();
    graph["Objects"][6]["Properties"]["Id"] = json!("shift");
    let report = inspect(&graph, TYPES, TEXTS);
    assert_eq!(report.status, ImportStatus::Invalid);
    finding(
        &report,
        "objects.json",
        "/Objects/6/Properties/Id",
        Action::Rejected,
        "repeated articy object ID",
    );

    let report = inspect(&objects(), TYPES, "{}");
    assert_eq!(report.status, ImportStatus::Invalid);
    finding(
        &report,
        "objects.json",
        "/Objects/3/Properties/Text",
        Action::Rejected,
        "Missing base-language text",
    );
}

#[test]
fn articy_import_flags_both_node_and_pin_scripts_and_preserves_the_gate() {
    let mut graph = objects();
    graph["Objects"][4]["Type"] = json!("Condition");
    graph["Objects"][4]["Properties"]["Expression"] = json!("weather.is_clear");
    graph["Objects"][4]["Properties"]["InputPins"][0]["Text"] = json!("shift.started");
    graph["Objects"][5]["Type"] = json!("Instruction");
    graph["Objects"][5]["Properties"]["Expression"] = json!("weather.report()");
    let report = inspect(&graph, TYPES, TEXTS);
    assert_eq!(report.status, ImportStatus::Partial);
    finding(
        &report,
        "objects.json",
        "/Objects/4/Properties/Expression",
        Action::Skipped,
        "schema query",
    );
    finding(
        &report,
        "objects.json",
        "/Objects/4/Properties/InputPins/0/Text",
        Action::Skipped,
        "visibility condition",
    );
    finding(
        &report,
        "objects.json",
        "/Objects/5/Properties/Expression",
        Action::Skipped,
        "schema effect",
    );
    assert!(
        report.files[0].source.contains(":: junction\n-> END\n"),
        "{report:#?}"
    );
}

#[test]
fn articy_import_distinguishes_possible_choices_and_ambiguous_automatic_branches() {
    let mut graph = objects();
    graph["Objects"][4]["Properties"]["OutputPins"][0]["Connections"] = json!([
        {"Target": "done", "TargetPin": "done_in"},
        {"Target": "0x0100000100000002", "TargetPin": "first_in"}
    ]);
    let report = inspect(&graph, TYPES, TEXTS);
    assert_eq!(report.status, ImportStatus::Partial);
    finding(
        &report,
        "objects.json",
        "/Objects/4/Properties/OutputPins",
        Action::Skipped,
        "choice candidates",
    );
    assert!(
        report.files[0].source.contains(":: junction\n-> END\n"),
        "{report:#?}"
    );

    graph["Objects"][4]["Properties"]["OutputPins"][0]["Connections"][1] =
        json!({"Target": "relay", "TargetPin": "relay_in"});
    let report = inspect(&graph, TYPES, TEXTS);
    assert_eq!(report.status, ImportStatus::Partial);
    finding(
        &report,
        "objects.json",
        "/Objects/4/Properties/OutputPins",
        Action::Skipped,
        "may be automatic branching",
    );
    assert!(
        report.files[0].source.contains(":: junction\n-> END\n"),
        "{report:#?}"
    );
}

#[test]
fn articy_import_rejects_path_aliases_before_reading_packages() {
    for path in [
        "../objects.json",
        "/objects.json",
        "C:/objects.json",
        r"sub\objects.json",
        "NUL.json",
        "con.more.json",
        "Com3.json",
        "lpt9.objects.json",
        "Texts.json",
    ] {
        let manifest = MANIFEST.replace("objects.json", &path.replace('\\', r"\\"));
        let error = articy_dependencies(&manifest).expect_err(path);
        assert!(error.contains("dependency path"), "{path}: {error}");
    }
}

#[test]
fn articy_import_keeps_unsupported_template_features_behind_a_barrier() {
    let mut graph = objects();
    graph["Objects"][3]["Template"] = json!({"Gate": {"Flag": "has_clearance"}});
    let report = inspect(&graph, TYPES, TEXTS);
    assert_eq!(report.status, ImportStatus::Partial);
    finding(
        &report,
        "objects.json",
        "/Objects/3/Template",
        Action::Skipped,
        "template features",
    );
    assert!(!report.files[0].source.contains("Ring the fog bell."));
}

#[test]
fn articy_import_refuses_malformed_layout_and_reports_cyclic_template_inheritance() {
    let malformed = ImportFile::new("manifest.json", "src/story.recite", "[]");
    let report = import(&ImportRequest::new(SourceFamily::Articy, &[malformed])).expect("report");
    assert_eq!(report.status, ImportStatus::Invalid);
    finding(
        &report,
        "manifest.json",
        "",
        Action::Rejected,
        "manifest/package JSON object",
    );

    let types = r#"{"ObjectDefinitions": [{"Type": "Dispatch", "InheritsFrom": "Dispatch"}]}"#;
    let report = inspect(&objects(), types, TEXTS);
    assert_eq!(report.status, ImportStatus::Partial);
    finding(
        &report,
        "objects.json",
        "/Objects/3/Type",
        Action::Skipped,
        "unresolved inheritance",
    );
    assert!(!report.files[0].source.contains("Ring the fog bell."));
}

#[test]
fn articy_localised_packages_never_speak_a_missing_key() {
    let mut graph = objects();
    let fragment = &mut graph["Objects"][3]["Properties"];
    fragment["Text"] = json!("Missing.Text");
    for technical in [json!("FirstCall"), Value::Null] {
        graph["Objects"][3]["Properties"]["TechnicalName"] = technical;
        let report = inspect(&graph, TYPES, TEXTS);
        assert_eq!(report.status, ImportStatus::Invalid);
        finding(
            &report,
            "objects.json",
            "/Objects/3/Properties/Text",
            Action::Rejected,
            "Missing base-language text",
        );
    }
}

#[test]
fn articy_rejects_a_reachable_silent_cycle() {
    let mut graph = objects();
    graph["Objects"][5]["Properties"]["Target"] = json!("junction");
    graph["Objects"][5]["Properties"]["TargetPin"] = json!("junction_in");
    let report = inspect(&graph, TYPES, TEXTS);
    assert_eq!(report.status, ImportStatus::Invalid);
    assert!(report.items.iter().any(|item| item.construct == "cycle"));
}

#[test]
fn articy_rejects_unrestorable_ids() {
    let graph = serde_json::from_str(&OBJECTS.replace("\"done\"", "\" done \"")).expect("objects");
    assert_eq!(inspect(&graph, TYPES, TEXTS).status, ImportStatus::Invalid);
}
