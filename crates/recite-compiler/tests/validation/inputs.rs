use recite_compiler::validation::{ProjectCompleteness, ValidationInput};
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
fn a_placeholder_the_schema_does_not_declare_is_reported_on_its_text() {
    let schema = schema(r#""name": {"type": "string"}"#);
    let report = validate(
        Some(&schema),
        "> @ycxgk0k\n  {name} counts {gold} gold.\n? @rthh7ab\n  Ask {topic}.\n  -> END\n",
    );
    assert_eq!(
        presentations(&report),
        [
            ("diagnostic-validate-045-undeclared-input", 3, 3, None),
            ("diagnostic-validate-045-undeclared-input", 5, 3, None),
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
fn plural_on_a_line_with_one_form_is_reported_on_its_value() {
    let report = validate(None, "> plural=remaining @rthh7ab\n  Letters left.\n");
    assert_eq!(
        presentations(&report),
        [("diagnostic-validate-046-single-form", 2, 10, Some(18))]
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
