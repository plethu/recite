use recite_compiler::compile::{CompileInput, CompileOptions, CompileReport, CompileRequest};
use recite_compiler::pot::extract_pot_with_schema;
use recite_core::DiagnosticSeverity;
use recite_core::compiled::{CompiledArgument, CompiledConditionExpression, CompiledStatementKind};
use recite_core::schema::{ProjectSchema, load_schema_manifest_str};

const SCHEMA: &str = r#"{
  "schema_version": 1,
  "registries": {"bay": {"values": ["two", "four"]}},
  "conditions": {
    "linked": {"params": [{"name": "from", "type": "registry:bay"}, {"name": "to", "type": "registry:bay"}]}
  },
  "effects": {
    "transfer": {
      "modes": ["immediate"],
      "params": [
        {"name": "from", "type": "registry:bay"},
        {"name": "to", "type": "registry:bay"},
        {"name": "count", "type": "int"}
      ]
    }
  }
}"#;

fn schema(text: &str) -> ProjectSchema {
    load_schema_manifest_str("schema.json", text)
        .schema
        .expect("valid schema")
}

fn compile(source: &str, schema: Option<&ProjectSchema>) -> CompileReport {
    let fingerprint = schema.map_or(
        recite_core::compiled::SchemaFingerprint::NoSchema,
        ProjectSchema::canonical_fingerprint,
    );
    CompileRequest::new(
        [CompileInput::new("a.recite", source)],
        CompileOptions::for_asset("a.recitec", fingerprint).expect("valid asset ID"),
        schema,
    )
    .asset()
    .expect("compile runs")
}

fn effect(call: &str) -> String {
    format!(":: start default\n! immediate {call}\n-> END\n")
}

fn effect_arguments(report: &CompileReport) -> &[CompiledArgument] {
    let asset = report.asset.as_ref().expect("compiled");
    &asset.dialogue.effects[0].args
}

#[test]
fn named_arguments_compile_in_schema_order() {
    let schema = schema(SCHEMA);
    let ordered = compile(&effect("transfer(two, to=four, count=3)"), Some(&schema));
    let named = compile(
        &effect("transfer(count=3, to=four, from=two)"),
        Some(&schema),
    );

    assert_eq!(ordered.diagnostics, []);
    assert_eq!(named.diagnostics, []);
    assert_eq!(effect_arguments(&ordered), effect_arguments(&named));
    assert_eq!(
        effect_arguments(&named)[0],
        CompiledArgument::Identifier("two".to_owned())
    );
}

#[test]
fn named_condition_arguments_compile_in_schema_order() {
    let report = compile(
        ":: start default\n:if not (linked(to=four, from=two))\n  -> END\n-> END\n",
        Some(&schema(SCHEMA)),
    );

    assert_eq!(report.diagnostics, []);
    let asset = report.asset.expect("compiled");
    let condition = asset
        .dialogue
        .statements
        .iter()
        .find_map(|statement| match &statement.kind {
            CompiledStatementKind::If { condition, .. } => Some(condition),
            _ => None,
        })
        .expect("an if statement");
    let CompiledConditionExpression::Not(inner) = condition else {
        panic!("expected not");
    };
    let CompiledConditionExpression::Call(call) = inner.as_ref() else {
        panic!("expected a call");
    };
    assert_eq!(
        call.args,
        ["two", "four"].map(|bay| CompiledArgument::Identifier(bay.to_owned()))
    );
}

#[test]
fn arguments_of_one_type_by_position_warn_and_still_compile() {
    let schema = schema(SCHEMA);
    let source = effect("transfer(two, four, 3)");
    let report = compile(&source, Some(&schema));

    assert!(report.is_ok());
    let [warning] = report.diagnostics.as_slice() else {
        panic!("expected one warning: {:?}", report.diagnostics);
    };
    assert_eq!(warning.code.as_str(), "RECITE_VALIDATE060");
    assert_eq!(warning.severity, DiagnosticSeverity::Warning);
    assert_eq!(warning.span.start.column(), 22);

    let catalogue = extract_pot_with_schema([CompileInput::new("a.recite", source)], &schema);
    assert!(catalogue.is_ok());
    assert_eq!(catalogue.diagnostics.len(), 1);
}

#[test]
fn reordering_the_schema_keeps_the_meaning_of_named_arguments() {
    let swapped = SCHEMA.replacen(
        r#"{"name": "from", "type": "registry:bay"},
        {"name": "to", "type": "registry:bay"},"#,
        r#"{"name": "to", "type": "registry:bay"},
        {"name": "from", "type": "registry:bay"},"#,
        1,
    );
    assert_ne!(swapped, SCHEMA);
    let report = compile(
        &effect("transfer(from=two, to=four, count=3)"),
        Some(&schema(&swapped)),
    );

    assert_eq!(report.diagnostics, []);
    assert_eq!(
        effect_arguments(&report)[1],
        CompiledArgument::Identifier("two".to_owned())
    );
}

#[test]
fn names_need_a_schema_to_say_where_they_go() {
    let report = compile(&effect("transfer(from=two)"), None);

    assert!(report.asset.is_none());
    assert_eq!(report.diagnostics[0].code.as_str(), "RECITE_VALIDATE059");
    assert!(compile(&effect("transfer(two)"), None).is_ok());
}

#[test]
fn type_errors_name_the_argument_they_are_about() {
    let schema = schema(SCHEMA);
    for call in [
        "transfer(count=many, from=two, to=four)",
        "transfer(two, to=four, count=many)",
    ] {
        let report = compile(&effect(call), Some(&schema));
        let messages = report
            .diagnostics
            .iter()
            .map(|diagnostic| diagnostic.message.as_str())
            .collect::<Vec<_>>();
        assert_eq!(
            messages,
            ["argument `count` for effect `transfer` expects int, but got identifier"],
            "{call}"
        );
    }
}
