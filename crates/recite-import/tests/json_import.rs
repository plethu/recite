#![cfg(test)]
//! What an import does with a JSON project that isn't as Recite would write it.

use recite_core::DiagnosticArgumentValue;
use recite_import::{
    ExportError, ExportFamily, ExportRequest, ExportSource, ImportFile, ImportReport,
    ImportRequest, ImportStatus, OriginalNames, OriginalNamesError, SourceFamily, export, import,
};
use serde_json::{Value, json};

fn project(statements: &Value) -> Value {
    json!({
        "format": "recite-dialogue",
        "format_version": 1,
        "name": "quay",
        "language": "en",
        "files": [{
            "path": "src/quay.recite",
            "blocks": [{ "id": "quay", "default": true, "statements": statements }],
        }],
    })
}

fn line(text: &str) -> Value {
    json!({ "type": "line", "id": "hello", "text": text })
}

fn read(project: &Value) -> ImportReport {
    read_source(&project.to_string())
}

fn read_source(source: &str) -> ImportReport {
    let files = [ImportFile::new("quay.json", "src/quay.recite", source)];
    import(&ImportRequest::new(SourceFamily::Json, &files)).expect("import")
}

fn details(report: &ImportReport) -> Vec<&str> {
    report
        .items
        .iter()
        .map(
            |item| match item.diagnostic.presentation.arguments().get("detail") {
                Some(DiagnosticArgumentValue::String(detail)) => detail.as_str(),
                other => panic!("no detail: {other:?}"),
            },
        )
        .collect()
}

#[test]
fn placeholders_with_other_names_or_types_are_bound() {
    let mut greeting = line("Morning, {who}.");
    greeting["placeholders"] = json!([{ "name": "who", "input": "player_name", "type": "string" }]);
    let report = read(&project(&json!([greeting])));
    assert_eq!(report.status, ImportStatus::Complete, "{report:#?}");
    assert_eq!(
        report.files[0].source,
        ":: quay default\n> bind=(who:string=$player_name) @hello\n  Morning, {who}.\n"
    );
}

#[test]
fn the_order_of_placeholders_and_named_arguments_does_not_matter() {
    let mut greeting = line("Hi {who}, {left} left.");
    greeting["placeholders"] = json!([
        { "name": "who", "input": "who", "type": "string" },
        { "name": "left", "input": "left", "type": "int" },
    ]);
    let give = json!({ "type": "effect", "mode": "immediate", "function": "give", "args": [
        { "parameter": "count", "value": 2 },
        { "parameter": "weight", "value": 1.50 },
    ] });
    let mut project = project(&json!([greeting, give]));
    project["schema"] = json!({
        "schema_version": 1,
        "inputs": { "who": { "type": "string" }, "left": { "type": "int" } },
        "effects": { "give": { "modes": ["immediate"], "params": [
            { "name": "weight", "type": "float" },
            { "name": "count", "type": "int" },
        ] } },
    });
    let report = read(&project);
    assert_eq!(report.status, ImportStatus::Complete, "{report:#?}");
}

#[test]
fn a_property_outside_the_format_is_reported_once() {
    let mut first = line("Hello.");
    first["colour"] = json!("red");
    let mut second = line("Again.");
    second["id"] = json!("again");
    second["colour"] = json!("blue");
    let report = read(&project(&json!([first, second])));
    assert_eq!(report.status, ImportStatus::Partial, "{report:#?}");
    assert_eq!(
        details(&report),
        [
            "`colour` isn't part of the format, so it's left out. (/files/0/blocks/0/statements/0/colour)"
        ]
    );
}

#[test]
fn text_that_recite_reads_as_something_else_is_refused() {
    for text in [
        "Hello.\n-> END",
        "Hello.\n? @go\n  Go.\n  -> END",
        "| Hello.",
    ] {
        let report = read(&project(&json!([line(text)])));
        assert_eq!(report.status, ImportStatus::Invalid, "{text}: {report:#?}");
    }
    let report = read(&project(&json!([line(" Hello.")])));
    assert_eq!(report.status, ImportStatus::Partial, "{report:#?}");
}

#[test]
fn a_file_is_only_written_inside_the_project() {
    for path in [
        "../quay.recite",
        "/quay.recite",
        "src/../../quay.recite",
        "C:quay.recite",
        "src\\quay.recite",
        "src/quay.toml",
        "generated/quay.recite",
        ".drafts/quay.recite",
        "quay.recite/more.recite",
    ] {
        let mut project = project(&json!([line("Hello.")]));
        project["files"][0]["path"] = json!(path);
        let report = read(&project);
        assert_eq!(report.status, ImportStatus::Invalid, "{path}: {report:#?}");
        assert_eq!(report.files, [], "{path}");
    }
}

#[test]
fn a_later_format_or_another_shape_is_refused() {
    let mut later = project(&json!([]));
    later["format_version"] = json!(2);
    let report = read(&later);
    assert_eq!(report.status, ImportStatus::Invalid);
    assert_eq!(
        details(&report),
        ["This version of Recite reads 1, not 2. (/format_version)"]
    );

    let report = read(&project(&json!([{ "type": "dance" }])));
    assert_eq!(report.status, ImportStatus::Invalid);
    assert!(details(&report)[0].contains("dance"), "{report:#?}");
}

#[test]
fn a_file_that_is_cut_short_is_reported_where_it_ends() {
    let source = project(&json!([line("Hello.")])).to_string();
    let files = [ImportFile::new(
        "quay.json",
        "src/quay.recite",
        &source[..80],
    )];
    let report = import(&ImportRequest::new(SourceFamily::Json, &files)).expect("import");
    assert!(details(&report)[0].starts_with("EOF"), "{report:#?}");
    assert_eq!(report.items.len(), 1);
}

#[test]
fn translations_without_a_line_are_left_out() {
    let mut project = project(&json!([line("Hello.")]));
    project["translations"] =
        json!([{ "language": "fr", "texts": { "hello": ["Salut."], "gone": ["Parti."] } }]);
    let report = read(&project);
    assert_eq!(report.status, ImportStatus::Partial, "{report:#?}");
    assert_eq!(
        details(&report),
        ["This translation is empty or has no line. (/translations/0/texts/gone)"]
    );
}

#[test]
fn a_plural_rule_cannot_ask_for_endless_forms() {
    let mut crates = line("One crate.");
    crates["plural"] = json!({ "text": "{n} crates.", "input": "n" });
    let mut project = project(&json!([crates]));
    project["translations"] = json!([{
        "language": "fr",
        "plural_forms": "nplurals=20000000; plural=0;",
        "texts": { "hello": ["Une caisse."] },
    }]);
    assert_eq!(read(&project).status, ImportStatus::Invalid);
}

#[test]
fn a_line_that_gains_a_speaker_is_reported() {
    let mut project = project(&json!([line("Hello.")]));
    project["files"][0]["blocks"][0]["speaker"] = json!("hale");
    let report = read(&project);
    assert_eq!(report.status, ImportStatus::Partial, "{report:#?}");
    assert!(details(&report)[0].starts_with("This line gets its block's speaker, `\"hale\"`."));
}

#[test]
fn a_scene_needs_a_block_and_speakers_that_exist() {
    let mut project = project(&json!([line("Hello.")]));
    project["scenes"] = json!([{ "id": "quay", "block": "pier", "participants": ["orla"] }]);
    project["schema"] = json!({ "schema_version": 1, "speakers": { "hale": {} } });
    let report = read(&project);
    assert_eq!(report.status, ImportStatus::Invalid);
    assert_eq!(
        details(&report),
        [
            "No block in the project has this ID. (/scenes/0/block)",
            "The schema doesn't declare the speaker `orla`. (/scenes/0/participants/0)",
        ]
    );
}

#[test]
fn a_name_that_changes_is_not_only_spacing() {
    let mut project = project(&json!([line("Hello.")]));
    project["files"][0]["blocks"][0]["id"] = json!("quay ");
    assert_eq!(read(&project).status, ImportStatus::Invalid);
}

#[test]
fn original_names_only_apply_to_their_family() {
    let mut project = project(&json!([line("Hello.")]));
    project["original_names"] = json!({
        "from": "yarn", "blocks": { "quay": "Quay" }, "ids": { "hello": "Hello" }
    });
    let report = read(&project);
    assert_eq!(report.status, ImportStatus::Complete, "{report:#?}");
    assert_eq!(report.family, SourceFamily::Json);
    let originals = OriginalNames::from(&report);
    assert_eq!(originals.family(), SourceFamily::Yarn);
    let wire = serde_json::to_value(&report).expect("structured report");
    let reviewed: ImportReport = serde_json::from_value(wire).expect("read report");
    assert_eq!(OriginalNames::from(&reviewed), originals);
    let file = &report.files[0];
    let sources = [ExportSource::new(&file.path, &file.source)];
    let mut ink = ExportRequest::new(ExportFamily::Ink, "quay", &sources);
    let native = export(&ink).expect("Ink export");
    ink.originals = Some(&originals);
    assert_eq!(export(&ink).expect("Ink with Yarn provenance"), native);
}

#[test]
fn a_project_rejects_invalid_original_names() {
    let mut other = line("Again.");
    other["id"] = json!("again");
    let mut project = project(&json!([line("Hello."), other]));
    for (names, problem) in [
        (json!(null), "object"),
        (json!(["yarn", {}, { "hello": "Hello" }]), "object"),
        (json!({ "from": "other" }), "unknown variant"),
        (json!({ "from": "yarn", "extra": {} }), "unknown field"),
        (
            json!({ "from": "yarn", "ids": { "hello": 1 } }),
            "invalid type",
        ),
        (
            json!({ "from": "yarn", "blocks": { "gone": "Gone" } }),
            "no block in the project",
        ),
        (
            json!({ "from": "yarn", "ids": { "quay": "Quay" } }),
            "no line or choice in the project",
        ),
        (
            json!({ "from": "yarn", "blocks": { "quay": "Quay\n---" } }),
            "invalid original block",
        ),
        (
            json!({ "from": "yarn", "ids": { "hello": "hello#lastline" } }),
            "invalid original line or choice",
        ),
        (
            json!({ "from": "ink", "ids": { "hello": "" } }),
            "invalid original line or choice",
        ),
        (
            json!({ "from": "yarn", "ids": { "hello": "again" } }),
            "both restore to \"again\"",
        ),
        (
            json!({ "from": "yarn", "ids": { "hello": "Hello", "again": "Hello" } }),
            "both restore to \"Hello\"",
        ),
    ] {
        project["original_names"] = names;
        let report = read(&project);
        assert_eq!(report.status, ImportStatus::Invalid, "{report:#?}");
        assert!(report.files.is_empty() && report.project.is_none());
        assert!(details(&report)[0].contains(problem), "{report:#?}");
    }
}

#[test]
fn duplicate_original_name_keys_are_rejected_before_they_can_be_overwritten() {
    let mut source = project(&json!([line("Hello.")])).to_string();
    assert_eq!(source.pop(), Some('}'));
    source
        .push_str(r#","original_names":{"from":"yarn","ids":{"hello":"Hello","hello":"HELLO"}}}"#);
    let report = read_source(&source);
    assert_eq!(report.status, ImportStatus::Invalid, "{report:#?}");
    assert!(
        details(&report)[0].contains("duplicate original-name key"),
        "{report:#?}"
    );
}

#[test]
fn json_export_checks_a_projects_original_names() {
    let names = OriginalNames::parse(
        "format_version = 1\nfrom = \"yarn\"\n[ids]\nhello = \"Hi #lastline\"\n",
    )
    .expect("sidecar");
    let sources = [ExportSource::new(
        "quay.recite",
        ":: quay default\n> @hello\n  Hello.\n",
    )];
    let mut request = ExportRequest::new(ExportFamily::Json, "quay", &sources);
    request.originals = Some(&names);
    assert!(matches!(
        export(&request),
        Err(ExportError::OriginalNames(
            OriginalNamesError::Invalid { .. }
        ))
    ));
}
