#![cfg(test)]
//! What Yarn Spinner's string tables become.

use std::fmt::Write;

use recite_core::po::PoDocument;
use recite_core::schema::load_schema_manifest_str;
use recite_import::{
    ImportFile, ImportReport, ImportRequest, ImportStatus, SourceFamily, TranslationTable, import,
};

const SCRIPT: &str = r#"title: Start
---
Ada: Hello, {$name}. #line:hello
[plural value={$n} one="One loaf" other="% loaves"/] left. #line:loaves
A \{b\} \[c\]. #line:escaped
[wave]Bread[/wave] #line:wave
<<if visited("Start")>>
    Again. #line:again
<<endif>>
-> Buy {$n} at {$price} #line:buy
===
"#;

/// The catalogue that a table with `rows` becomes, and what's reported about it.
fn translate(language: &str, rows: &[(&str, &str)]) -> (String, Vec<String>) {
    let rows = rows.iter().map(|(id, text)| (*id, *text, ""));
    let report = read(language, &table(rows), None);
    (catalog(&report), details(&report))
}

fn table<'a>(rows: impl IntoIterator<Item = (&'a str, &'a str, &'a str)>) -> String {
    let mut table = "language,id,text,file,node,lineNumber,lock,comment\n".to_owned();
    for (id, text, lock) in rows {
        let text = text.replace('"', "\"\"");
        writeln!(table, "xx,line:{id},\"{text}\",a.yarn,Start,1,{lock},").expect("written");
    }
    table
}

fn read(language: &str, table: &str, schema: Option<&str>) -> ImportReport {
    let schema = schema.map(|schema| {
        let report = load_schema_manifest_str("schema.json", schema);
        report.into_result().expect("schema").0
    });
    let files = [ImportFile::new("a.yarn", "src/a.recite", SCRIPT)];
    let translations = [TranslationTable::new(language, "table.csv", table)];
    let mut request = ImportRequest::new(SourceFamily::Yarn, &files);
    request.language = Some("en");
    request.schema = schema.as_ref();
    request.translations = &translations;
    import(&request).expect("import")
}

fn catalog(report: &ImportReport) -> String {
    let project = report.project.as_ref().expect("project");
    let contents = &project.catalogs[0].contents;
    PoDocument::parse(contents.as_str()).unwrap_or_else(|error| panic!("{error}\n{contents}"));
    contents.clone()
}

/// What's reported about the table, with its lines.
fn details(report: &ImportReport) -> Vec<String> {
    let items = report.items.iter();
    items
        .filter(|item| item.provenance.file == "table.csv")
        .map(|item| {
            let diagnostic = &item.diagnostic;
            let detail = diagnostic.compatibility_message().unwrap_or_default();
            format!("{}: {detail}", item.provenance.record_key)
        })
        .collect()
}

/// The translation in `catalog` of the entry for `context`, with its flags.
fn entry(catalog: &str, context: &str) -> String {
    let start = format!("msgctxt \"{context}\"");
    let entry = catalog
        .split("\n\n")
        .find(|entry| entry.contains(&start))
        .unwrap_or_else(|| panic!("no {context} in {catalog}"));
    let lines = entry
        .lines()
        .filter(|line| line.starts_with("msgstr") || line.starts_with("#,"));
    lines.collect::<Vec<_>>().join("\n")
}

#[test]
fn a_row_is_the_translation_of_its_line() {
    let (catalog, details) = translate(
        "pl",
        &[
            ("hello", "Ada: Cześć, {0}."),
            (
                "loaves",
                r#"Zostało [plural value={0} one="Jeden" few="% bochenki" many="% bochenków" other="% bochenka"/]."#,
            ),
            ("escaped", r"-> {b} \[c\]"),
            ("wave", "[wave]Chleb[/wave]"),
            ("buy", "Kup za {1}: {0}"),
        ],
    );
    assert_eq!(details, Vec::<String>::new());
    assert!(catalog.contains("Language: pl"), "{catalog}");
    assert_eq!(entry(&catalog, "hello"), r#"msgstr "Cześć, {name}.""#);
    assert_eq!(
        entry(&catalog, "loaves"),
        "msgstr[0] \"Zostało Jeden.\"\nmsgstr[1] \"Zostało {n} bochenki.\"\nmsgstr[2] \"Zostało \
         {n} bochenków.\""
    );
    assert_eq!(entry(&catalog, "escaped"), r#"msgstr "-> \\{b\\} \\[c\\]""#);
    assert_eq!(entry(&catalog, "wave"), r#"msgstr "[wave]Chleb[/wave]""#);
    assert_eq!(entry(&catalog, "buy"), r#"msgstr "Kup za {price}: {n}""#);
}

#[test]
fn a_plural_form_for_several_counts_shows_the_count() {
    for (language, text, translated) in [
        (
            "ru",
            r#"[plural value={0} one="% хлеб" few="% хлеба" many="% хлебов" other="% хлеба"/]"#,
            "msgstr[0] \"{n} хлеб\"\nmsgstr[1] \"{n} хлеба\"\nmsgstr[2] \"{n} хлебов\"",
        ),
        (
            "ja",
            r#"[plural value={0} other="パン%個"/]"#,
            "msgstr[0] \"パン{n}個\"",
        ),
    ] {
        let (catalog, details) = translate(language, &[("loaves", text)]);
        assert_eq!(details, Vec::<String>::new());
        assert_eq!(entry(&catalog, "loaves"), translated);
    }
}

#[test]
fn a_row_without_a_translation_leaves_its_line_to_translate() {
    let (catalog, details) = translate("fr", &[("hello", "Ada: Hello, {0}."), ("wave", " ")]);
    assert_eq!(details, Vec::<String>::new());
    assert_eq!(entry(&catalog, "hello"), r#"msgstr """#);
    assert_eq!(entry(&catalog, "wave"), r#"msgstr """#);
    assert_eq!(entry(&catalog, "loaves"), "msgstr[0] \"\"\nmsgstr[1] \"\"");
}

/// Yarn Spinner's editor writes the start of the original text's SHA-256 as its lock.
#[test]
fn a_translation_of_earlier_text_is_fuzzy() {
    let table = table([
        ("hello", "Ada: Salut, {0}.", "00000000"),
        ("wave", "(NEEDS UPDATE) (NEEDS UPDATE) Pain", ""),
        ("escaped", "Un.", "52cfb0be"),
    ]);
    let report = read("fr", &table, None);
    let catalog = catalog(&report);
    assert_eq!(
        entry(&catalog, "hello"),
        "#, fuzzy\nmsgstr \"Salut, {name}.\""
    );
    assert_eq!(entry(&catalog, "wave"), "#, fuzzy\nmsgstr \"Pain\"");
    assert_eq!(entry(&catalog, "escaped"), "msgstr \"Un.\"");
    insta::assert_snapshot!(details(&report).join("\n"));
}

#[test]
fn a_translation_that_recite_cannot_have_is_reported() {
    let (catalog, details) = translate(
        "fr",
        &[
            ("hello", "Ada: Salut."),
            ("loaves", r#"[plural value={0} one="Un" other="Des"/]"#),
            ("escaped", r#"[plural value="1" one="a" other="b"/]"#),
            ("wave", "Pain"),
            ("again", "Encore."),
            ("gone", "Parti."),
            ("buy", "{0}"),
        ],
    );
    insta::assert_snapshot!(details.join("\n"));
    assert_eq!(entry(&catalog, "hello"), r#"msgstr """#);
    assert_eq!(entry(&catalog, "wave"), r#"msgstr """#);
}

#[test]
fn a_plural_needs_one_in_its_line_and_a_rule_for_its_language() {
    let plural = r#"[plural value={0} one="Un" other="%"/]"#;
    let (_, details) = translate("fr", &[("hello", plural)]);
    insta::assert_snapshot!(details.join("\n"));
    let (catalog, details) = translate("br", &[("loaves", plural), ("wave", "[wave]Bara[/wave]")]);
    insta::assert_snapshot!(details.join("\n"));
    assert_eq!(entry(&catalog, "wave"), r#"msgstr "[wave]Bara[/wave]""#);
}

#[test]
fn a_speaker_with_another_name_gets_a_display_name_to_translate() {
    let rows = [("hello", "エイダ: こんにちは、{0}。", "")];
    let report = read("ja", &table(rows), None);
    let catalog = catalog(&report);
    assert_eq!(entry(&catalog, "hello"), r#"msgstr "こんにちは、{name}。""#);
    assert_eq!(
        entry(&catalog, "dialogue_speaker:Ada"),
        r#"msgstr "エイダ""#
    );
    let schema = report.schema.expect("schema");
    assert!(schema.contains(r#""display_name": "Ada""#), "{schema}");
}

#[test]
fn a_speaker_the_project_s_schema_has_no_name_for_is_reported() {
    let schema = r#"{
        "schema_version": 1,
        "speakers": { "Ada": {} },
        "inputs": { "name": { "type": "string" }, "n": { "type": "int" }, "price": { "type": "string" } },
        "markup": { "wave": { "requires_closing": true, "translatable": true } }
    }"#;
    let rows = [("hello", "Adèle: Salut, {0}.", "")];
    let report = read("fr", &table(rows), Some(schema));
    assert_ne!(
        report.status,
        ImportStatus::Invalid,
        "{:#?}",
        report.native_diagnostics
    );
    insta::assert_snapshot!(details(&report).join("\n"));
}

#[test]
fn a_table_that_is_not_one_is_reported() {
    for table in ["name,text\na,b\n", "id,text\nline:hello,\"a\nb"] {
        let report = read("fr", table, None);
        assert_eq!(report.status, ImportStatus::Partial, "{table}");
        assert_eq!(details(&report).len(), 1, "{:#?}", report.items);
    }
}

/// Scripts play in their own language as they're written.
#[test]
fn a_table_for_the_language_of_the_scripts_is_left_out() {
    let report = read("EN", &table([("hello", "Ada: Hi.", "")]), None);
    let project = report.project.expect("project");
    assert_eq!(project.language, "en");
    assert_eq!(project.catalogs, []);
}
