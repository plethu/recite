//! What a JSON export has.
use std::collections::BTreeMap;

use recite_compiler::compile::{CompileInput, CompileOptions, CompileRequest};
use recite_core::compiled::CompiledDialoguePayload;
use recite_core::po::PoDocument;
use recite_core::schema::load_schema_manifest_str;
use recite_import::{ExportCatalog, ExportFamily, ExportRequest, ExportSource, export};
use serde_json::{Value, json};

const SCHEMA: &str = include_str!("fixtures/export/schema.json");
const SOURCES: [(&str, &str); 4] = [
    (
        "src/ferry.recite",
        include_str!("fixtures/export/src/ferry.recite"),
    ),
    (
        "src/harbour.recite",
        include_str!("fixtures/export/src/harbour.recite"),
    ),
    (
        "src/signals.recite",
        include_str!("fixtures/export/src/signals.recite"),
    ),
    (
        "src/town/market.recite",
        include_str!("fixtures/export/src/town/market.recite"),
    ),
];

/// Recite source written from nothing but the export compiles to the same dialogue.
#[test]
fn the_dialogue_can_be_rebuilt_from_the_export() {
    let sources = SOURCES.map(|(path, source)| (path.to_owned(), source.to_owned()));
    let exported = exported(&sources, SCHEMA);
    let rebuilt = Rebuilder::new(&exported).sources();
    let schema = exported["schema"].to_string();
    assert_eq!(self::exported(&rebuilt, &schema), exported, "{rebuilt:#?}");
    assert_eq!(
        compiled(&rebuilt, &schema),
        compiled(&sources, SCHEMA),
        "{rebuilt:#?}"
    );
}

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

fn exported(sources: &[(String, String)], schema: &str) -> Value {
    let schema = load_schema_manifest_str("schema.json", schema)
        .into_result()
        .expect("schema")
        .0;
    let sources = sources
        .iter()
        .map(|(path, source)| ExportSource::new(path, source))
        .collect::<Vec<_>>();
    let mut request = ExportRequest::new(ExportFamily::Json, "harbour", &sources);
    request.schema = Some(&schema);
    let report = export(&request).expect("export");
    assert_eq!(report.items, []);
    serde_json::from_str(&report.files[0].contents).expect("JSON")
}

/// The compiled dialogue, without where it was in the source or how its conditions were spelled.
fn compiled(sources: &[(String, String)], schema: &str) -> CompiledDialoguePayload {
    let schema = load_schema_manifest_str("schema.json", schema)
        .into_result()
        .expect("schema")
        .0;
    let options = CompileOptions::for_asset("harbour", schema.canonical_fingerprint())
        .expect("asset options");
    let inputs = sources
        .iter()
        .map(|(path, source)| CompileInput::new(path, source));
    let report = CompileRequest::new(inputs, options, Some(&schema))
        .asset()
        .expect("compile");
    let mut payload = report
        .asset
        .unwrap_or_else(|| panic!("{:#?}", report.diagnostics))
        .dialogue
        .into_payload();
    payload.sources.clear();
    payload.source_maps.clear();
    for choice in &mut payload.choices {
        choice.availability_requirement_source_text = None;
    }
    payload
}

struct Rebuilder<'a> {
    files: &'a [Value],
    /// The file each block is in.
    homes: BTreeMap<&'a str, &'a str>,
}

impl<'a> Rebuilder<'a> {
    fn new(document: &'a Value) -> Self {
        let files = list(&document["files"]);
        let homes = files
            .iter()
            .flat_map(|file| {
                list(&file["blocks"])
                    .iter()
                    .map(|block| (text(&block["id"]), text(&file["path"])))
            })
            .collect();
        Self { files, homes }
    }

    fn sources(&self) -> Vec<(String, String)> {
        self.files
            .iter()
            .map(|file| (text(&file["path"]).to_owned(), self.file(file)))
            .collect()
    }

    fn file(&self, file: &Value) -> String {
        let mut lines = list(&file["comments"])
            .iter()
            .map(|comment| format!("# {}", text(comment)))
            .collect::<Vec<_>>();
        for block in list(&file["blocks"]) {
            let mut header = format!(":: {}", text(&block["id"]));
            if block["default"] == true {
                header.push_str(" default");
            }
            if let Some(speaker) = block["speaker"].as_str() {
                header.extend([" speaker=", speaker]);
            }
            header.push_str(&metadata(block));
            // Effects are known by their line, so the layout counts.
            if !lines.is_empty() {
                lines.push(String::new());
            }
            lines.push(header);
            let mut statements = self.statements(&block["statements"]);
            // The export names the speaker of every line, and a line can leave out its block's.
            if let Some(speaker) = block["speaker"].as_str() {
                let inherited = format!("> speaker={speaker}");
                for line in &mut statements {
                    *line = line.replacen(&inherited, ">", 1);
                }
            }
            lines.extend(statements);
        }
        lines.join("\n") + "\n"
    }

    fn statements(&self, statements: &Value) -> Vec<String> {
        list(statements)
            .iter()
            .flat_map(|statement| self.statement(statement))
            .collect()
    }

    fn statement(&self, statement: &Value) -> Vec<String> {
        match text(&statement["type"]) {
            "line" => self.line(statement),
            "choice" => self.choice(statement),
            "jump" => vec![format!("-> {}", self.target(statement))],
            "if" => {
                let mut lines = vec![format!(":if {}", condition(&statement["condition"]))];
                lines.extend(indented(self.statements(&statement["then"])));
                if !list(&statement["else"]).is_empty() {
                    lines.push(":else".to_owned());
                    lines.extend(indented(self.statements(&statement["else"])));
                }
                lines
            }
            "match" => {
                let cases = list(&statement["cases"]).iter().flat_map(|case| {
                    let value = case["value"].as_str().unwrap_or("_");
                    let mut lines = vec![format!(":case {value}")];
                    lines.extend(indented(self.statements(&case["statements"])));
                    indented(lines)
                });
                std::iter::once(format!(":match {}", call(statement)))
                    .chain(cases)
                    .collect()
            }
            "effect" => vec![format!(
                "! {} {}",
                text(&statement["mode"]),
                call(statement)
            )],
            "comment" => vec![format!("# {}", text(&statement["text"]))],
            other => panic!("unknown statement {other}"),
        }
    }

    fn line(&self, line: &Value) -> Vec<String> {
        let mut header = ">".to_owned();
        if let Some(speaker) = line["speaker"].as_str() {
            header.extend([" speaker=", speaker]);
        }
        if let Some(input) = line["plural"]["input"].as_str() {
            header.extend([" plural=", input]);
        }
        header.extend([&metadata(line), " @", text(&line["id"])]);
        let mut lines = vec![header];
        lines.extend(indented(text(&line["text"]).lines().map(str::to_owned)));
        if let Some(plural) = line["plural"]["text"].as_str() {
            lines.extend(indented([format!("| {plural}")]));
        }
        let choices = list(&line["choices"]).iter();
        lines.extend(indented(choices.flat_map(|choice| self.choice(choice))));
        lines
    }

    fn choice(&self, choice: &Value) -> Vec<String> {
        let mut header = "?".to_owned();
        if let Some(reason) = choice["reason"].as_str() {
            header.extend([" reason=", reason]);
        }
        if !choice["requires"].is_null() {
            header.extend([" requires=(", &condition(&choice["requires"]), ")"]);
        }
        match &choice["echo"] {
            Value::Null => {}
            Value::String(kind) => header.extend([" echo=", kind]),
            line => header.extend([" echo=line(", text(&line["line"]), ")"]),
        }
        header.extend([&metadata(choice), " @", text(&choice["id"])]);
        let mut lines = vec![header];
        lines.extend(indented(text(&choice["text"]).lines().map(str::to_owned)));
        lines.extend(indented([format!("-> {}", self.target(choice))]));
        lines
    }

    fn target(&self, from: &Value) -> String {
        match from["target"].as_str() {
            Some(block) => format!("{}::{block}", self.homes[block]),
            None => "END".to_owned(),
        }
    }
}

fn condition(value: &Value) -> String {
    let joined = |operator: &str| {
        value
            .get(if operator == " and " { "all" } else { "any" })
            .map(|parts| {
                let parts = list(parts).iter().map(condition).collect::<Vec<_>>();
                format!("({})", parts.join(operator))
            })
    };
    if let Some(function) = value.get("call") {
        return call(function);
    }
    if let Some(inner) = value.get("not") {
        return format!("not {}", condition(inner));
    }
    joined(" and ")
        .or_else(|| joined(" or "))
        .unwrap_or_else(|| panic!("unknown condition {value}"))
}

fn call(value: &Value) -> String {
    let args = list(&value["args"])
        .iter()
        .map(|arg| format!("{}={}", text(&arg["parameter"]), scalar(&arg["value"])))
        .collect::<Vec<_>>();
    format!("{}({})", text(&value["function"]), args.join(", "))
}

fn metadata(value: &Value) -> String {
    list(&value["metadata"])
        .iter()
        .map(|entry| {
            let value = match &entry["value"] {
                Value::Array(values) => {
                    let values = values.iter().map(scalar).collect::<Vec<_>>();
                    format!("[{}]", values.join(", "))
                }
                value => scalar(value),
            };
            format!(" {}={value}", text(&entry["key"]))
        })
        .collect::<Vec<_>>()
        .concat()
}

fn scalar(value: &Value) -> String {
    match value.get("identifier") {
        Some(identifier) => text(identifier).to_owned(),
        None => value.to_string(),
    }
}

fn indented(lines: impl IntoIterator<Item = String>) -> Vec<String> {
    lines.into_iter().map(|line| format!("  {line}")).collect()
}

/// A list, which the export leaves out when it's empty.
fn list(value: &Value) -> &[Value] {
    value.as_array().map_or(&[], Vec::as_slice)
}

fn text(value: &Value) -> &str {
    value
        .as_str()
        .unwrap_or_else(|| panic!("not text: {value}"))
}
