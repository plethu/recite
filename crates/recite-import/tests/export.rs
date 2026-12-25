#![cfg(test)]

use recite_compiler::compile::{CompileInput, CompileOptions, CompileRequest};
use recite_core::markup::DeclaredTags;
use recite_core::po::PoDocument;
use recite_core::schema::load_schema_manifest_str;
use recite_import::{
    ExportCatalog, ExportFamily, ExportReport, ExportRequest, ExportSource, ImportFile,
    ImportRequest, ImportStatus, OriginalNames, SourceFamily, export, import,
};

const SCHEMA: &str = include_str!("fixtures/export/schema.json");
const HARBOUR: &str = include_str!("fixtures/export/src/harbour.recite");
const MARKET: &str = include_str!("fixtures/export/src/town/market.recite");
const SIGNALS: &str = include_str!("fixtures/export/src/signals.recite");
const FRENCH: &str = include_str!("fixtures/export/locales/fr.po");
const POLISH: &str = include_str!("fixtures/export/locales/pl.po");

fn harbour() -> ExportReport {
    let schema = load_schema_manifest_str("schema.json", SCHEMA)
        .into_result()
        .expect("schema")
        .0;
    let sources = [
        ExportSource::new("src/harbour.recite", HARBOUR),
        ExportSource::new("src/signals.recite", SIGNALS),
        ExportSource::new("src/town/market.recite", MARKET),
    ];
    let [french, polish] = [FRENCH, POLISH].map(|source| {
        PoDocument::parse_with_tags("<po>", source, DeclaredTags::from(&schema)).expect("catalogue")
    });
    let catalogs = [
        ExportCatalog::new("locales/fr.po", &french),
        ExportCatalog::new("locales/pl.po", &polish),
    ];
    let mut request = ExportRequest::new(ExportFamily::Yarn, "harbour", &sources);
    request.schema = Some(&schema);
    request.catalogs = &catalogs;
    request.starts = &["quay"];
    export(&request).expect("export")
}

fn one(source: &str) -> ExportReport {
    let sources = [ExportSource::new("scene.recite", source)];
    export(&ExportRequest::new(ExportFamily::Yarn, "scene", &sources)).expect("export")
}

#[test]
fn the_exported_project_compiles_in_recite() {
    let schema = load_schema_manifest_str("schema.json", SCHEMA)
        .into_result()
        .expect("schema")
        .0;
    let options = CompileOptions::for_asset("harbour", schema.canonical_fingerprint())
        .expect("asset options");
    let inputs = [
        CompileInput::new("src/harbour.recite", HARBOUR),
        CompileInput::new("src/signals.recite", SIGNALS),
        CompileInput::new("src/town/market.recite", MARKET),
    ];
    let report = CompileRequest::new(inputs, options, Some(&schema))
        .asset()
        .expect("compile");
    assert!(report.asset.is_some(), "{:#?}", report.diagnostics);
}

#[test]
fn a_project_exports_every_construct() {
    let report = harbour();
    let files = report
        .files
        .iter()
        .map(|file| format!("--- {}\n{}", file.path, file.contents))
        .collect::<Vec<_>>()
        .concat();
    insta::assert_snapshot!("yarn_project", files);
    let items = report
        .items
        .iter()
        .map(|item| {
            let span = &item.diagnostic.span;
            format!(
                "{}:{}:{} {:?} {}\n",
                span.file,
                span.start.line(),
                span.start.column(),
                item.issue,
                item.diagnostic.compatibility_message().unwrap_or_default()
            )
        })
        .collect::<Vec<_>>()
        .concat();
    insta::assert_snapshot!("yarn_items", items);
    assert_eq!(report.starts, ["quay"]);
}

#[test]
fn an_imported_project_goes_back_under_its_own_names() {
    let source = concat!(
        "title: Counter\n---\n",
        "Nadia: Fresh rye. #line:RyeOffer\n",
        "Nadia: Still warm. #line:0a1b\n",
        "<<jump END>>\n===\n",
        "\n",
        "title: END\n---\n",
        "Mind the step. #line:step\n===\n",
    );
    let files = [ImportFile::new("bakery.yarn", "src/bakery.recite", source)];
    let imported = import(&ImportRequest::new(SourceFamily::Yarn, &files)).expect("import");
    assert_eq!(imported.status, ImportStatus::Complete, "{imported:#?}");
    let originals = OriginalNames::from(&imported);
    let sources = [ExportSource::new(
        &imported.files[0].path,
        &imported.files[0].source,
    )];
    let mut request = ExportRequest::new(ExportFamily::Yarn, "bakery", &sources);
    request.originals = Some(&originals);
    let exported = export(&request).expect("export");
    assert_eq!(exported.files[0].path, "bakery.yarn");
    assert_eq!(exported.files[0].contents, source);
    assert!(exported.items.is_empty(), "{:#?}", exported.items);
}

#[test]
fn a_name_yarn_refuses_gets_a_free_one() {
    let report = one(concat!(
        ":: a.b\n> @one\n  One.\n-> a_b\n",
        ":: a_b\n> @two\n  Two.\n-> a.b\n",
    ));
    let source = &report.files[0].contents;
    assert!(source.contains("title: a_b_2\n---\nOne. #line:one\n<<jump a_b>>"));
    assert!(source.contains("title: a_b\n---\nTwo. #line:two\n<<jump a_b_2>>"));
}

#[test]
fn a_renamed_tag_is_reported_once() {
    let schema = r#"{
      "schema_version": 1,
      "types": {},
      "registries": {},
      "speakers": {},
      "conditions": {},
      "effects": {},
      "markup": {"out-loud": {"requires_closing": true, "translatable": true}}
    }"#;
    let schema = load_schema_manifest_str("schema.json", schema)
        .into_result()
        .expect("schema")
        .0;
    let source = ":: a\n> @one\n  [out-loud]One[/out-loud]\n> @two\n  [out-loud]Two[/out-loud]\n";
    let sources = [ExportSource::new("scene.recite", source)];
    let mut request = ExportRequest::new(ExportFamily::Yarn, "scene", &sources);
    request.schema = Some(&schema);
    let report = export(&request).expect("export");
    assert!(
        report.files[0]
            .contents
            .contains("[out_loud]One[/out_loud] #line:one"),
        "{}",
        report.files[0].contents
    );
    assert_eq!(report.items.len(), 1, "{:#?}", report.items);
}

#[test]
fn what_only_a_project_without_a_schema_allows_is_reported() {
    let report = one(concat!(
        ":: a\n:if has(key)\n  > @one\n    One.\n",
        ":if has(key, \"rope\")\n  > @two\n    [_low]Two[/_low][/loud].\n-> END\n",
    ));
    let source = &report.files[0].contents;
    assert!(source.contains("[t_low]Two[/t_low]. #line:two"), "{source}");
    let definitions = report
        .files
        .iter()
        .find(|file| file.path == "scene.ysls.json")
        .expect("definitions");
    let definitions: serde_json::Value = serde_json::from_str(&definitions.contents).expect("JSON");
    let parameters = &definitions["functions"][0]["parameters"];
    assert_eq!(parameters[0].get("defaultValue"), None);
    assert_eq!(parameters[1]["defaultValue"], "");
    assert_eq!(details(&report).len(), 2, "{:#?}", report.items);
}

#[test]
fn a_language_yarn_may_not_count_in_is_reported_once() {
    let source =
        ":: a\n> plural=n @one\n  One.\n  | {n}.\n> plural=n @two\n  Two.\n  | {n}!\n-> END\n";
    let sources = [ExportSource::new("scene.recite", source)];
    let catalogue = |language: &str| {
        let header = format!("msgid \"\"\nmsgstr \"\"\n\"Language: {language}\\n\"\n");
        PoDocument::parse_with_tags("<po>", &header, DeclaredTags::default()).expect("catalogue")
    };
    let expected = [
        (
            "sr",
            "In `sr`, Yarn Spinner uses the same plural text for 1 and 21.",
        ),
        (
            "sr_Latn",
            "In `sr-Latn`, Yarn Spinner may use the same plural text for every count.",
        ),
        (
            "vi",
            "In `vi`, Yarn Spinner may use the same plural text for every count.",
        ),
    ];
    for (language, detail) in expected {
        let catalogue = catalogue(language);
        let catalogs = [ExportCatalog::new("locales/a.po", &catalogue)];
        let mut request = ExportRequest::new(ExportFamily::Yarn, "scene", &sources);
        request.catalogs = &catalogs;
        let report = export(&request).expect("export");
        assert_eq!(details(&report), [detail], "{language}");
    }
}

fn details(report: &ExportReport) -> Vec<&str> {
    report
        .items
        .iter()
        .filter_map(|item| item.diagnostic.compatibility_message())
        .collect()
}

#[test]
fn what_follows_a_prompt_is_kept_as_a_comment() {
    let report = one(concat!(
        ":: a\n> @one\n  One.\n  ? @go\n    Go.\n    -> END\n",
        "# Later.\n",
        "? @stay\n  Stay.\n  -> a\n",
        ":if has(key)\n  > @two\n    Two\n    lines.\n",
        ":: b\n> @three\n  Three.\n",
    ));
    let source = &report.files[0].contents;
    let expected = concat!(
        "One. #line:one\n-> Go. #line:go\n  <<stop>>\n",
        "// Later.\n",
        "// ? @stay\n//   Stay.\n//   -> a\n",
        "// :if has(key)\n//   > @two\n//     Two\n//     lines.\n===\n",
    );
    assert!(source.contains(expected), "{source}");
    assert_eq!(report.items.len(), 1, "{:#?}", report.items);
    assert_eq!(report.items[0].diagnostic.span.start.line(), 8);
}
