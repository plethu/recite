#![cfg(test)]
//! The schema an import from Yarn Spinner works out.

use recite_core::schema::load_schema_manifest_str;
use recite_import::{
    ImportFile, ImportReport, ImportRequest, ImportStatus, Location, SourceFamily, VariableValue,
    import,
};
use serde_json::{Value, json};

#[test]
fn a_schema_has_everything_the_dialogue_uses() {
    let report = node(concat!(
        "Captain Hale: [wave]Hi[/wave], {$name}.[pause/] #tone:dry #aside\n",
        "Nadia: [plural value={$crates} one=\"A crate.\" other=\"% crates.\"/] #tone:dry\n",
        "<<if tide(1) == \"low\">>\n<<give lantern 2>>\n<<elseif tide(1) == \"high\">>\n",
        "<<give rope 1.5>>\n<<endif>>\n",
        "<<set $gold += 1>>\n",
        "-> Go. <<if has(\"key\") and $gold > 3>> #tone:3\n-> Stay.\n",
    ));
    assert_eq!(report.status, ImportStatus::Complete, "{report:#?}");
    let source = &report.files[0].source;
    assert!(source.contains("give(\"lantern\", 2.0)"), "{source}");
    assert!(source.contains("tone=\"dry\""), "{source}");
    let call = |params: Value| json!({ "modes": ["blocking"], "params": params });
    let field = |targets: Value, value_type: &str| json!({ "targets": targets, "type": value_type, "repeatable": false });
    let tag = |has_text: bool| json!({ "requires_closing": has_text, "translatable": has_text, "allows_nesting": true });
    assert_eq!(
        used(&report),
        json!({
            "speakers": { "Captain_Hale": { "display_name": "Captain Hale" }, "Nadia": {} },
            "inputs": { "crates": { "type": "int" }, "name": { "type": "string" } },
            "types": { "tide": { "kind": "enum", "values": ["high", "low"] } },
            "conditions": {
                "gold_over": { "params": [{ "name": "value", "type": "int" }], "returns": "bool" },
                "has": { "params": [{ "name": "value", "type": "string" }], "returns": "bool" },
                "tide": { "params": [{ "name": "value", "type": "int" }], "returns": "enum:tide" },
            },
            "effects": {
                "change_gold": call(json!([{ "name": "amount", "type": "int" }])),
                "give": call(json!([
                    { "name": "value_1", "type": "string" }, { "name": "value_2", "type": "float" },
                ])),
            },
            "metadata": {
                "aside": field(json!(["line"]), "bool"),
                "tone": field(json!(["choice", "line"]), "string"),
            },
            "markup": { "pause": tag(false), "wave": tag(true) },
        })
    );
}

#[test]
fn a_script_that_contradicts_itself_has_no_schema() {
    for (body, reason, line) in [
        (
            "<<give rope>>\n<<give rope 2>>",
            "`give` is used with 1 and with 2 arguments",
            "<<give rope 2>>",
        ),
        (
            "<<if tide() == \"low\">>\nLow.\n<<endif>>\n<<if tide()>>\nHigh.\n<<endif>>",
            "yes or no in one place",
            "<<if tide()>>",
        ),
        (
            "[wave]Hi[/wave]\n[wave/]Hi",
            "`[wave]` has text inside it in one place",
            "[wave/]Hi",
        ),
    ] {
        let report = node(body);
        assert_eq!(report.status, ImportStatus::Partial, "{report:#?}");
        assert_eq!(report.schema, None);
        let [item] = &report.items[..] else {
            panic!("{:#?}", report.items)
        };
        let detail = item.diagnostic.compatibility_message().expect("detail");
        assert!(
            detail.starts_with("The project has no schema. "),
            "{detail}"
        );
        assert!(detail.contains(reason), "{detail}");
        let Location::Text { span } = &item.provenance.location else {
            panic!("{item:#?}")
        };
        let at = body
            .lines()
            .zip(3..)
            .find(|(_, at)| *at == span.start.line());
        assert_eq!(at.map(|(text, _)| text), Some(line));
        assert_ne!(report.files[0].source, "");
    }
}

#[test]
fn text_is_as_the_script_spells_it() {
    let report = node(concat!(
        "<<door 007>>\n<<door A1>>\n<<flag True>>\n<<flag maybe>>\n",
        "Hi. #ver:1.0\nHi. #ver:beta\n",
        "<<if near(1.50)>>\nHi.\n<<endif>>\n<<if near(true)>>\nHi.\n<<endif>>\n<<if near(\"a\")>>\nHi.\n<<endif>>",
    ));
    assert_eq!(report.status, ImportStatus::Complete, "{report:#?}");
    let source = &report.files[0].source;
    for text in [
        "door(\"007\")",
        "door(\"A1\")",
        "flag(\"True\")",
        "ver=\"1.0\"",
        "ver=\"beta\"",
        "near(\"1.50\")",
        "near(\"true\")",
    ] {
        assert!(source.contains(text), "{text} is missing from {source}");
    }
}

#[test]
fn a_count_is_a_whole_number() {
    let plural = "[plural value={$n} one=\"A crate.\" other=\"% crates.\"/]";
    let report = node(&format!("You have {{$n}}.\n{plural}"));
    assert_eq!(report.status, ImportStatus::Complete, "{report:#?}");
    assert_eq!(used(&report)["inputs"]["n"]["type"], "int");
    assert_eq!(
        report.variables[0].starting_value,
        VariableValue::Integer(0)
    );

    let report = node(&format!("<<set $n += 0.5>>\n{plural}"));
    let messages = report.items.iter().map(|item| &item.diagnostic);
    let mut details = messages.filter_map(|diagnostic| diagnostic.compatibility_message());
    assert!(
        details.any(|detail| detail.contains("`$n` isn't always a whole number")),
        "{:#?}",
        report.items
    );
}

/// The parts of the schema that aren't empty, apart from its version.
fn used(report: &ImportReport) -> Value {
    let text = report.schema.as_deref().expect("schema");
    assert!(
        load_schema_manifest_str("schema.json", text)
            .into_result()
            .is_ok()
    );
    let mut schema: Value = serde_json::from_str(text).expect("json");
    let sections = schema.as_object_mut().expect("object");
    sections.retain(|_, section| {
        section
            .as_object()
            .is_some_and(|section| !section.is_empty())
    });
    schema
}

fn node(body: &str) -> ImportReport {
    let source = format!("title: Start\n---\n{body}\n===\n");
    let files = [ImportFile::new("a.yarn", "a.recite", &source)];
    import(&ImportRequest::new(SourceFamily::Yarn, &files)).expect("import")
}
