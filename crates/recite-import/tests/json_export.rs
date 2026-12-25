//! What a JSON export has.
use recite_core::po::PoDocument;
use recite_import::{ExportCatalog, ExportFamily, ExportRequest, ExportSource, export};
use serde_json::{Value, json};

#[test]
fn an_export_keeps_what_compiling_loses() {
    let source = concat!(
        ":: quay default mood=calm tags=[dawn, \"low tide\", 2, 1.5, true]\n",
        "# Before the bell.\n",
        "> bind=(who:string=$player_name) @greet\n  Morning, {who}.\n",
        "? @leave\n  Leave.\n  -> scene.recite::END\n",
        ":: END\n> @gone\n  {name} is gone.\n-> END\n",
    );
    let sources = [ExportSource::new("scene.recite", source)];
    let report =
        export(&ExportRequest::new(ExportFamily::Json, "scene", &sources)).expect("export");
    let document: Value = serde_json::from_str(&report.files[0].contents).expect("JSON");
    let blocks = json!([
        {
            "id": "quay",
            "default": true,
            "metadata": [
                { "key": "mood", "value": { "identifier": "calm" } },
                {
                    "key": "tags",
                    "value": [{ "identifier": "dawn" }, "low tide", 2, 1.5, true],
                },
            ],
            "statements": [
                { "type": "comment", "text": "Before the bell." },
                {
                    "type": "line",
                    "id": "greet",
                    "text": "Morning, {who}.",
                    "placeholders": [{ "name": "who", "input": "player_name", "type": "string" }],
                },
                { "type": "choice", "id": "leave", "text": "Leave.", "target": "END" },
            ],
        },
        {
            "id": "END",
            "statements": [
                {
                    "type": "line",
                    "id": "gone",
                    "text": "{name} is gone.",
                    "placeholders": [{ "name": "name", "input": "name" }],
                },
                { "type": "jump", "target": null },
            ],
        },
    ]);
    assert_eq!(document["files"][0]["blocks"], blocks);
}

#[test]
fn only_an_export_to_json_keeps_variants_of_a_translation() {
    let sources = [ExportSource::new(
        "scene.recite",
        ":: quay default\n> @a\n  Come in.\n> @b\n  Sit.\n> @c\n  Now.\n",
    )];
    let catalogue = concat!(
        "msgid \"\"\nmsgstr \"\"\n\"Language: fr\\n\"\n\n",
        "msgctxt \"a\"\nmsgid \"Come in.\"\nmsgstr \"Entre.\"\n\n",
        "msgctxt \"a&formal\"\nmsgid \"Come in.\"\nmsgstr \"Entrez.\"\n\n",
        "#, fuzzy\nmsgctxt \"b\"\nmsgid \"Sit.\"\nmsgstr \"Assis.\"\n\n",
        "msgctxt \"c&formal\"\nmsgid \"Not yet.\"\nmsgstr \"Pas encore.\"\n",
    );
    let document = PoDocument::parse(catalogue).expect("catalogue");
    let catalogs = [ExportCatalog::new("locales/fr.po", &document)];
    let export_to = |family| {
        let mut request = ExportRequest::new(family, "scene", &sources);
        request.catalogs = &catalogs;
        export(&request).expect("export")
    };

    let report = export_to(ExportFamily::Json);
    assert_eq!(report.items, []);
    let exported: Value = serde_json::from_str(&report.files[0].contents).expect("JSON");
    let texts = json!({ "a": ["Entre."], "a&formal": ["Entrez."] });
    assert_eq!(exported["translations"][0]["texts"], texts);

    for family in [ExportFamily::Ink, ExportFamily::Twee, ExportFamily::Yarn] {
        let report = export_to(family);
        let lines = report
            .items
            .iter()
            .map(|item| item.diagnostic.span.start.line())
            .collect::<Vec<_>>();
        assert_eq!(lines, [9, 18], "{family:?}: {:#?}", report.items);
    }
}
