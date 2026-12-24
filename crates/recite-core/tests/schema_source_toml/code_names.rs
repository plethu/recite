use recite_core::schema::{
    ProducerFreshness, SchemaSource, SchemaSourceEdit, SchemaTypeDefinition,
    compare_schema_producer_freshness, load_schema_manifest_str, load_schema_source_str,
};

const HEADER: &str = "schema_version = 1\n[producer]\nid = \"tests\"\n";

const NAMED: &str = r#"
[types."鍵"]
kind = "enum"
values = ["金", "銀"]
code_name = "key"
value_code_names = { "金" = "gold" }
[speakers."宿屋"]
code_name = "innkeeper"
[conditions."鍵がある"]
code_name = "has_key"
params = [{ name = "鍵", type = "enum:鍵", code_name = "wanted" }]
[effects."渡す"]
code_name = "give"
modes = ["immediate"]
params = [{ name = "品", type = "string", code_name = "item" }]
"#;

fn load(declarations: &str) -> SchemaSource {
    let report = load_schema_source_str("schema.toml", &format!("{HEADER}{declarations}"));
    assert_eq!(report.diagnostics, []);
    report.source.expect("loads")
}

fn errors(declarations: &str) -> Vec<(String, String)> {
    let source = format!("{HEADER}{declarations}");
    let report = load_schema_source_str("schema.toml", &source);
    let diagnostics = report.diagnostics.into_iter().map(|diagnostic| {
        let line = source
            .lines()
            .nth(diagnostic.span.start.line() as usize - 1);
        let from_start = line
            .expect("points into the source")
            .chars()
            .skip(diagnostic.span.start.column() as usize - 1);
        (diagnostic.message, from_start.collect())
    });
    diagnostics.collect()
}

#[test]
fn an_exported_manifest_keeps_code_names() {
    let source = load(NAMED);
    let manifest = load_schema_manifest_str("schema.json", &source.export_json());
    assert_eq!(manifest.diagnostics, []);
    assert_eq!(manifest.schema.as_ref(), Some(source.schema()));
    let params = &source.schema().conditions["鍵がある"].params;
    assert_eq!(params[0].code_name.as_deref(), Some("wanted"));
}

#[test]
fn a_changed_code_name_outdates_the_export_but_not_compiled_dialogue() {
    let before = load(NAMED);
    for code_name in [
        "key",
        "gold",
        "innkeeper",
        "has_key",
        "wanted",
        "give",
        "item",
    ] {
        let quoted = format!("\"{code_name}\"");
        let after = load(&NAMED.replace(&quoted, "\"other\""));
        assert_eq!(before.schema_fingerprint(), after.schema_fingerprint());
        assert!(
            matches!(
                compare_schema_producer_freshness(before.schema(), after.schema()),
                ProducerFreshness::Mismatch { .. }
            ),
            "{code_name}"
        );
    }
}

#[test]
fn a_code_name_has_to_be_a_name_for_something_that_exists() {
    let errors = errors(
        "[types.key]\nkind = \"enum\"\nvalues = [\"gold\"]\nvalue_code_names = { silver = \"ag\" }\n\
         [speakers.ada]\ncode_name = \"Ada Lovelace\"\n",
    );
    assert_eq!(errors.len(), 2, "{errors:?}");
    assert_eq!(
        errors[0].0,
        "`value_code_names` includes `silver`, which isn't a value of type `key`"
    );
    assert!(errors[0].1.starts_with("silver ="), "{errors:?}");
    assert!(errors[1].1.starts_with("\"Ada Lovelace\""), "{errors:?}");
}

#[test]
fn only_what_generated_code_declares_takes_a_code_name() {
    for declarations in [
        "[registries.item]\nvalues = [\"lamp\"]\ncode_name = \"thing\"\n",
        "[availability_reasons.locked]\ntemplate = \"{key}\"\n\
         params = [{ name = \"key\", type = \"string\", code_name = \"k\" }]\n",
    ] {
        let errors = errors(declarations);
        assert!(
            errors[0].0.contains("unknown field `code_name`"),
            "{errors:?}"
        );
    }
}

#[test]
fn a_bare_key_in_another_script_asks_for_quotes() {
    for (declaration, needs_quotes) in [("[speakers.Élodie]\n", true), ("[speakers.!]\n", false)] {
        let source = format!("{HEADER}{declaration}");
        let report = load_schema_source_str("schema.toml", &source);
        let help = report.diagnostics[0].help_presentation.as_ref();
        assert_eq!(help.is_some(), needs_quotes, "{declaration}");
    }
}

#[test]
fn edits_keep_code_names_with_what_they_name() {
    let mut source = load(NAMED);
    let mut set_values = |values: &[&str]| {
        source
            .apply_edit(SchemaSourceEdit::SetEnumValues {
                name: "鍵".to_owned(),
                values: values.iter().map(|&value| value.to_owned()).collect(),
            })
            .expect("edits");
        let SchemaTypeDefinition::Enum(definition) = &source.schema().types["鍵"];
        definition.value_code_names.clone()
    };
    assert_eq!(set_values(&["金"])["金"], "gold");
    assert!(set_values(&["銀"]).is_empty());

    let effect = source.schema().effects["渡す"].clone();
    source
        .apply_edit(SchemaSourceEdit::AddEffect {
            name: "売る".to_owned(),
            definition: effect.clone(),
        })
        .expect("adds");
    assert_eq!(source.schema().effects["売る"], effect);
}
