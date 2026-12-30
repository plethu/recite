use recite_compiler::validation::{ProjectCompleteness, ValidationInput};
use recite_core::SourceExtent;
use recite_core::ast::{LineInterpolation, PluralInput};
use recite_core::schema::{ProjectSchema, load_schema_manifest_str};

use super::*;

fn schema(inputs: &str) -> ProjectSchema {
    load_schema_manifest_str(
        "schema/inputs.schema.json",
        &format!(r#"{{"schema_version": 1, "inputs": {{{inputs}}}}}"#),
    )
    .schema
    .expect("valid schema")
}

fn validate(schema: Option<&ProjectSchema>, body: &str) -> ValidationReport {
    let source = format!(":: start default\n{body}-> END\n");
    let files = [lower("dialogue/start.recite", &source)];
    validate_inputs(
        files.iter().map(ValidationInput::all_complete),
        schema,
        ProjectCompleteness::Complete,
    )
}

/// Each diagnostic's presentation and the line and columns it covers.
fn presentations(report: &ValidationReport) -> Vec<(&str, u32, u32, Option<u32>)> {
    report
        .diagnostics
        .iter()
        .map(|diagnostic| {
            let presentation = diagnostic.presentation.as_ref().expect("presentation");
            assert!(diagnostic.record().is_ok(), "{diagnostic:?}");
            (
                presentation.id().as_str(),
                diagnostic.span.start.line(),
                diagnostic.span.start.column(),
                diagnostic.span.end.map(|end| end.column()),
            )
        })
        .collect()
}

#[test]
fn placeholders_read_the_inputs_the_schema_declares() {
    let schema = schema(r#""name": {"type": "string"}, "gold": {"type": "int"}"#);
    let report = validate(
        Some(&schema),
        "> @ycxgk0k\n  {name} counts {gold} gold.\n? @rthh7ab\n  Pay {gold}.\n  -> END\n",
    );
    assert_codes(&report, []);
}

#[test]
fn a_placeholder_the_schema_does_not_declare_is_reported_on_its_name() {
    let schema = schema(r#""name": {"type": "string"}"#);
    let report = validate(
        Some(&schema),
        "> @ycxgk0k\n  {name} counts {gold} gold.\n? @rthh7ab\n  Ask {topic}.\n  -> END\n",
    );
    assert_eq!(
        presentations(&report),
        [
            ("diagnostic-validate-045-undeclared-input", 3, 18, Some(21)),
            ("diagnostic-validate-045-undeclared-input", 5, 8, Some(12)),
        ]
    );
}

#[test]
fn without_a_schema_placeholders_need_no_declaration() {
    let report = validate(None, "> @ycxgk0k\n  {name} counts {gold} gold.\n");
    assert_codes(&report, []);
}

#[test]
fn a_bound_line_does_not_read_inputs() {
    let schema = schema("");
    let report = validate(
        Some(&schema),
        "> bind=(name:string=$display) @ycxgk0k\n  Hello, {name}.\n",
    );
    assert_codes(&report, []);
}

#[test]
fn a_plural_line_names_the_int_input_that_picks_its_form() {
    let schema = schema(r#""remaining": {"type": "int"}"#);
    let report = validate(
        Some(&schema),
        "> plural=remaining @rthh7ab\n  One letter left.\n  | {remaining} letters left.\n",
    );
    assert_codes(&report, []);
}

#[test]
fn a_plural_input_may_be_named_count() {
    let schema = schema(r#""count": {"type": "int"}"#);
    let report = validate(
        Some(&schema),
        "> plural=count @rthh7ab\n  One letter.\n  | {count} letters.\n",
    );
    assert_codes(&report, []);
}

#[test]
fn a_plural_line_without_plural_is_reported_on_its_plural_form() {
    let report = validate(
        None,
        "> @rthh7ab\n  One letter left.\n  | {remaining} letters left.\n",
    );
    assert_eq!(
        presentations(&report),
        [("diagnostic-validate-046-missing-input", 4, 5, Some(29))]
    );
}

#[test]
fn plural_metadata_on_a_single_form_line_or_choice_does_not_require_an_input() {
    let report = validate(
        None,
        "> plural=remaining @rthh7ab\n  Letters left.\n? plural=2 @ycxgk0k\n  Go.\n  -> END\n",
    );
    assert_codes(&report, []);
}

#[test]
fn an_explicit_plural_selector_in_a_single_form_ast_is_rejected() {
    let mut file = lower(
        "dialogue/start.recite",
        ":: start default\n> @rthh7ab\n  One.\n-> END\n",
    );
    let Statement::Line(line) = &mut file.blocks[0].statements[0] else {
        panic!("expected line");
    };
    line.interpolation = LineInterpolation::Inputs {
        plural: Some(PluralInput::new("remaining", SourceExtent::of(&line.span))),
    };
    let report = validate_inputs(
        [ValidationInput::all_complete(&file)],
        None,
        ProjectCompleteness::Complete,
    );
    assert_eq!(
        presentations(&report),
        [("diagnostic-validate-046-single-form", 2, 1, None)]
    );
}

#[test]
fn a_plural_input_must_be_a_declared_int() {
    let body = "> plural=remaining @rthh7ab\n  One letter left.\n  | Some letters left.\n";
    let report = validate(Some(&schema(r#""remaining": {"type": "float"}"#)), body);
    assert_eq!(
        presentations(&report),
        [("diagnostic-validate-046-input-type", 2, 10, Some(18))]
    );
    let report = validate(Some(&schema("")), body);
    assert_eq!(
        presentations(&report),
        [("diagnostic-validate-045-undeclared-input", 2, 10, Some(18))]
    );
}

#[test]
fn count_on_a_plural_line_that_names_another_input_is_reported() {
    let report = validate(
        None,
        "> plural=remaining @rthh7ab\n  One letter left.\n  | {count} letters left.\n",
    );
    assert_eq!(
        presentations(&report),
        [("diagnostic-validate-046-count-placeholder", 4, 5, Some(25))]
    );
}

/// Validates a header the parser rejects a field of, as the language server does: the parse
/// diagnostics stand, and validation runs with the recovered participation.
fn validate_recovered(body: &str) -> (Vec<String>, Vec<String>) {
    let source = format!(":: start default\n{body}-> END\n");
    let lowered = parse("dialogue/start.recite", &source).lower_source_file();
    let participation =
        recite_compiler::validation::ValidationParticipation::from_recovery(lowered.recovery);
    let report = validate_inputs(
        [ValidationInput::new(&lowered.source_file, participation)],
        None,
        ProjectCompleteness::Complete,
    );
    let ids = |diagnostics: &[Diagnostic]| {
        diagnostics
            .iter()
            .map(|diagnostic| {
                let presentation = diagnostic.presentation.as_ref().expect("presentation");
                presentation.id().as_str().to_owned()
            })
            .collect::<Vec<_>>()
    };
    (ids(&lowered.diagnostics), ids(&report.diagnostics))
}

#[test]
fn a_rejected_plural_field_is_not_reported_missing() {
    let (parse, validation) =
        validate_recovered("> plural=Bad-Name @rthh7ab\n  One.\n  | {n} of them.\n");
    assert_eq!(parse, ["diagnostic-parse-008"]);
    assert_eq!(validation, Vec::<String>::new());
}

#[test]
fn an_undeclared_plural_input_is_reported_once_on_plural() {
    let report = validate(
        Some(&schema("")),
        "> plural=letters @rthh7ab\n  {letters} letter.\n  | {letters} letters.\n",
    );
    assert_eq!(
        presentations(&report),
        [("diagnostic-validate-045-undeclared-input", 2, 10, Some(16))]
    );
}

#[test]
fn count_reading_another_plural_input_is_not_also_undeclared() {
    let report = validate(
        Some(&schema(r#""gold": {"type": "int"}"#)),
        "> plural=gold @rthh7ab\n  One coin.\n  | {count} coins.\n",
    );
    assert_eq!(
        presentations(&report),
        [("diagnostic-validate-046-count-placeholder", 4, 5, Some(18))]
    );
}

#[test]
fn a_bound_plural_line_without_count_is_reported_on_its_plural_form() {
    let report = validate(
        None,
        "> plural=gold bind=(n:int=$n) @rthh7ab\n  One {n}.\n  | Many {n}.\n",
    );
    assert_eq!(
        presentations(&report),
        [("diagnostic-validate-046-missing-count", 4, 5, Some(13))]
    );
}
