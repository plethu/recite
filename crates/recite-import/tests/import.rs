#![cfg(test)]

use recite_import::{
    FieldMapping, ImportFile, ImportReport, ImportRequest, ImportStatus, OriginalNames,
    SourceFamily, import,
};

fn run(
    family: SourceFamily,
    file: &str,
    source: &str,
    mapping: Option<&FieldMapping>,
) -> ImportReport {
    let files = [ImportFile::new(file, "imported.recite", source)];
    let mut request = ImportRequest::new(family, &files);
    request.mapping = mapping;
    import(&request).expect("import contract")
}

#[test]
fn complete_fixtures_have_deterministic_source_and_provenance() {
    let mapping = serde_json::from_str(include_str!("../../../fixtures/import/mapping.json"))
        .expect("mapping");
    for (family, name, source) in [
        (
            SourceFamily::Json,
            "lines.json",
            include_str!("../../../fixtures/import/lines.json"),
        ),
        (
            SourceFamily::Csv,
            "lines.csv",
            include_str!("../../../fixtures/import/lines.csv"),
        ),
        (
            SourceFamily::Twee,
            "passages.twee",
            include_str!("../../../fixtures/import/passages.twee"),
        ),
        (
            SourceFamily::Ink,
            "knots.ink",
            include_str!("../../../fixtures/import/knots.ink"),
        ),
        (
            SourceFamily::Yarn,
            "nodes.yarn",
            include_str!("../../../fixtures/import/nodes.yarn"),
        ),
    ] {
        let mapping = matches!(family, SourceFamily::Json | SourceFamily::Csv).then_some(&mapping);
        let report = run(family, name, source, mapping);
        assert_eq!(report.status, ImportStatus::Complete, "{name}: {report:#?}");
        assert_eq!(report, run(family, name, source, mapping));
        assert!(report.files[0].source.contains("The signal returns."));
        assert!(
            report.files[0]
                .mappings
                .iter()
                .all(|mapping| mapping.provenance.file == name)
        );
        insta::assert_json_snapshot!(name, report);
    }
}

#[test]
fn generated_sources_nest_with_the_requested_indent() {
    let source = include_str!("../../../fixtures/import/knots.ink");
    let files = [ImportFile::new("knots.ink", "imported.recite", source)];
    let mut request = ImportRequest::new(SourceFamily::Ink, &files);
    request.indent = recite_core::Indent::Tab;
    let report = import(&request).expect("import contract");
    assert_eq!(report.status, ImportStatus::Complete, "{report:#?}");
    let generated = &report.files[0].source;
    assert!(generated.contains("\n\tThe signal returns."), "{generated}");
    assert!(
        !generated.lines().any(|line| line.starts_with(' ')),
        "{generated}"
    );
}

#[test]
fn files_imported_together_reach_each_others_blocks_and_share_one_default() {
    let files = [
        ImportFile::new(
            "north/input.twee",
            "src/north/input.recite",
            ":: Start\nHello.\n[[Go->The End]]\n",
        ),
        ImportFile::new(
            "south/input.twee",
            "src/south/input.recite",
            ":: Start\nHi.\n:: The End\nBye.\n",
        ),
    ];
    let report = import(&ImportRequest::new(SourceFamily::Twee, &files)).expect("report");
    assert_eq!(report.status, ImportStatus::Complete, "{report:#?}");
    assert_eq!(report.default_block.as_deref(), Some("Start"));
    let [north, south] = &report.files[..] else {
        panic!("two sources: {report:#?}");
    };
    assert!(north.source.starts_with(":: Start default\n"));
    assert!(south.source.starts_with(":: Start_2\n"), "{}", south.source);
    assert!(south.source.contains(":: The_End\n"));
    assert!(
        north
            .source
            .contains("-> src/south/input.recite::The_End\n"),
        "{}",
        north.source
    );
}

#[test]
fn a_target_defined_in_two_other_files_is_rejected_rather_than_guessed() {
    let files = [
        ImportFile::new("a.twee", "src/a.recite", ":: Start\nHello.\n[[Go->Dock]]\n"),
        ImportFile::new("b.twee", "src/b.recite", ":: Dock\nHi.\n"),
        ImportFile::new("c.twee", "src/c.recite", ":: Dock\nHey.\n"),
    ];
    let report = import(&ImportRequest::new(SourceFamily::Twee, &files)).expect("report");
    assert_eq!(report.status, ImportStatus::Invalid);
    let item = report
        .items
        .iter()
        .find(|item| item.construct == "jump")
        .expect("ambiguous jump item");
    assert_eq!(item.provenance.file, "a.twee");
    let diagnostic = serde_json::to_string(&item.diagnostic).expect("diagnostic");
    assert!(
        diagnostic.contains("src/b.recite, src/c.recite"),
        "{diagnostic}"
    );
}

#[test]
fn unmapped_fields_keep_precise_json_pointer_and_csv_header_locations() {
    let mapping = serde_json::from_str(r#"{"block":"node","text":"text"}"#).expect("mapping");
    let json = run(
        SourceFamily::Json,
        "input.json",
        r#"[{"node":"start","text":"Hello.","a/b~c":42}]"#,
        Some(&mapping),
    );
    assert_eq!(json.status, ImportStatus::Partial);
    assert_eq!(
        serde_json::to_value(&json.items[0].provenance.location).expect("location")["pointer"],
        "/0/a~1b~0c"
    );
    let csv = run(
        SourceFamily::Csv,
        "input.csv",
        "node,text,unused\nstart,Hello.,x\n",
        Some(&mapping),
    );
    assert_eq!(csv.status, ImportStatus::Partial);
    let location = serde_json::to_value(&csv.items[0].provenance.location).expect("location");
    assert_eq!(location["row"], 2);
    assert_eq!(location["column"], 3);
    assert_eq!(location["header"], "unused");
}

#[test]
fn duplicate_fields_ambiguous_mappings_and_malformed_records_are_invalid() {
    let mapping: FieldMapping =
        serde_json::from_str(r#"{"block":"node","text":"text"}"#).expect("mapping");
    for source in [
        r#"[{"node":"a","node":"b","text":"Hello."}]"#,
        r#"[{"node":"a","text":3}]"#,
        "{}",
        "[",
        r#"[{"node":"a"}]"#,
    ] {
        let report = run(SourceFamily::Json, "bad.json", source, Some(&mapping));
        assert_eq!(report.status, ImportStatus::Invalid, "{source}");
        assert_ne!(report.items, []);
    }
    let bad_mapping = serde_json::from_str(r#"{"block":"same","text":"same"}"#).expect("mapping");
    assert_eq!(
        run(SourceFamily::Json, "bad.json", "[]", Some(&bad_mapping)).status,
        ImportStatus::Invalid
    );
    for source in [
        "node,text,text\na,b,c",
        "node,text\na,b,c",
        "node,text\na",
        "",
    ] {
        assert_eq!(
            run(SourceFamily::Csv, "bad.csv", source, Some(&mapping)).status,
            ImportStatus::Invalid
        );
    }
}

#[test]
fn native_validation_rejects_unknown_targets_and_duplicate_authored_ids() {
    let mapping = serde_json::from_str(include_str!("../../../fixtures/import/mapping.json"))
        .expect("mapping");
    let records: Vec<serde_json::Value> =
        serde_json::from_str(include_str!("../../../fixtures/import/lines.json"))
            .expect("source records");
    let mut unknown_target = records.clone();
    unknown_target[1]["node"] = "Missing".into();
    let mut duplicate_id = records;
    duplicate_id[1]["id"] = "ffee6p8".into();
    for records in [unknown_target, duplicate_id] {
        let source = serde_json::to_string(&records).expect("invalid source records");
        let report = run(SourceFamily::Json, "bad.json", &source, Some(&mapping));
        assert_eq!(report.status, ImportStatus::Invalid);
        assert_ne!(report.native_diagnostics, []);
        assert!(
            !report.files[0].source.is_empty(),
            "invalid source remains inspectable"
        );
    }
}

#[test]
fn conditional_blocks_are_held_back_instead_of_emitting_unconditional_text() {
    for (family, source) in [
        (
            SourceFamily::Ink,
            "=== safe ===\nHello.\n-> END\n=== unsafe ===\n{flag:\nSecret.\n}\n",
        ),
        (
            SourceFamily::Yarn,
            "title: safe\n---\nHello.\n===\ntitle: unsafe\n---\n<<if $flag>>\nSecret.\n<<endif>>\n===\n",
        ),
        (
            SourceFamily::Twee,
            ":: safe\nHello.\n:: unsafe\n<<if $flag>>\nSecret.\n<</if>>\n",
        ),
    ] {
        let report = run(family, "input", source, None);
        assert_eq!(report.status, ImportStatus::Partial);
        assert!(report.files[0].source.contains("Hello."));
        assert!(!report.files[0].source.contains("Secret."));
        assert!(
            report
                .items
                .iter()
                .any(|item| item.construct == "held_back")
        );
        insta::assert_json_snapshot!(format!("partial_{family:?}"), report);
    }
}

#[test]
fn unsupported_yarn_headers_and_truncated_nodes_do_not_become_dialogue() {
    let report = run(
        SourceFamily::Yarn,
        "input.yarn",
        "title: a\ntags: hidden\n---\nHello.\n===\n",
        None,
    );
    assert_eq!(report.status, ImportStatus::Invalid);
    assert!(!report.files[0].source.contains("tags:"));
    assert_eq!(
        run(
            SourceFamily::Yarn,
            "input.yarn",
            "title: a\n---\nHello.",
            None
        )
        .status,
        ImportStatus::Invalid
    );
}

#[test]
fn migration_never_turns_record_text_into_native_statements() {
    let mapping = serde_json::from_str(r#"{"block":"node","text":"text"}"#).expect("mapping");
    for text in [
        "! immediate steal()",
        "> @ffee6p8",
        ":: injected",
        "Hello.\n-> END",
        "{variable}",
    ] {
        let source = serde_json::json!([{"node":"start","text":text}]).to_string();
        let report = run(SourceFamily::Json, "input.json", &source, Some(&mapping));
        assert_ne!(report.status, ImportStatus::Complete);
        assert!(!report.files[0].source.contains(text));
    }
}

#[test]
fn original_names_lead_back_to_the_source_tool() {
    let source = concat!(
        "title: Start\n---\n",
        "One. #line:Abc\n",
        "Two. #line:abc\n",
        "Three. #line:7f\n",
        "Four. #line:a.b\n",
        "Five. #line:ffee6p8\n",
        "Six.\n",
        "===\n",
    );
    let report = run(SourceFamily::Yarn, "a.yarn", source, None);
    assert_eq!(report.status, ImportStatus::Complete, "{report:#?}");
    let names = OriginalNames::from(&report);
    assert_eq!(names.family(), SourceFamily::Yarn);
    let lines = report.files[0]
        .mappings
        .iter()
        .filter(|mapping| mapping.construct == "line")
        .map(|mapping| mapping.generated_id.as_str())
        .collect::<Vec<_>>();
    let originals = lines.iter().map(|id| names.id(id)).collect::<Vec<_>>();
    assert_eq!(
        originals,
        ["Abc", "abc", "7f", "a.b", "ffee6p8", lines[5]],
        "{lines:?}"
    );
    let written = names.to_toml_string();
    assert!(!written.contains("ffee6p8"), "{written}");
    assert_eq!(OriginalNames::parse(&written).expect("reads back"), names);

    let twee = run(
        SourceFamily::Twee,
        "a.twee",
        ":: The Cellar\nDark.\n[[Up->The_Cellar]]\n\n:: The_Cellar\nLight.\n",
        None,
    );
    let names = OriginalNames::from(&twee);
    let blocks = twee.files[0]
        .block_names()
        .map(str::to_owned)
        .collect::<Vec<_>>();
    assert_eq!(blocks, ["The Cellar", "The_Cellar"]);
    assert_eq!(names.block("The_Cellar_2"), "The Cellar");
    assert_eq!(names.block("The_Cellar"), "The_Cellar");
}

#[test]
fn original_names_from_a_newer_format_are_refused() {
    let error = OriginalNames::parse("format_version = 2\nfrom = \"yarn\"\n").expect_err("refused");
    assert!(error.to_string().contains("format_version 2"), "{error}");
}
