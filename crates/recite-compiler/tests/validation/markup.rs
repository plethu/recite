use std::collections::BTreeMap;

use recite_core::DiagnosticSeverity;
use recite_core::schema::{MarkupDefinition, ProjectSchema};

use super::*;

fn markup_schema() -> ProjectSchema {
    let mut schema = ProjectSchema::empty_v1();
    schema.markup = BTreeMap::from([
        ("em".to_owned(), MarkupDefinition::new(true, true)),
        ("pause".to_owned(), MarkupDefinition::new(false, false)),
        ("shake".to_owned(), {
            let mut markup = MarkupDefinition::new(true, true);
            markup.allows_nesting = false;
            markup
        }),
        ("slow".to_owned(), MarkupDefinition::new(true, true)),
    ]);
    schema
}

#[test]
fn accepts_schema_declared_inline_markup_on_lines_and_choices() {
    let schema = markup_schema();
    let files = [lower(
        "dialogue/start.recite",
        concat!(
            ":: start default\n",
            "> @c1qdb71\n",
            "  [slow]Hello [em]there[/em][/slow]\n",
            "  ? @ask\n",
            "    [pause]Ask now.\n",
            "    -> END\n",
        ),
    )];

    let report = validate_inputs(
        files
            .iter()
            .map(recite_compiler::validation::ValidationInput::all_complete),
        Some(&schema),
        recite_compiler::validation::ProjectCompleteness::Complete,
    );

    assert!(report.is_ok(), "valid markup should pass: {report:?}");
}

#[test]
fn reports_unknown_inline_markup_tags_on_tag_names() {
    let schema = markup_schema();
    let files = [lower(
        "dialogue/start.recite",
        concat!(
            ":: start default\n",
            "> @e343ftd\n",
            "  [ghost]Hello[/ghost]\n",
        ),
    )];

    let report = validate_inputs(
        files
            .iter()
            .map(recite_compiler::validation::ValidationInput::all_complete),
        Some(&schema),
        recite_compiler::validation::ProjectCompleteness::Complete,
    );

    assert_codes(&report, ["RECITE_VALIDATE022", "RECITE_VALIDATE022"]);
    assert_spans(&report, [(3, 4), (3, 17)]);
}

#[test]
fn reports_multiline_inline_markup_spans_at_author_visible_columns() {
    let schema = markup_schema();
    let files = [lower(
        "dialogue/start.recite",
        concat!(
            ":: start default\n",
            "> @kwk8czf\n",
            "  First line.\n",
            "  [ghost]Second line.\n",
        ),
    )];

    let report = validate_inputs(
        files
            .iter()
            .map(recite_compiler::validation::ValidationInput::all_complete),
        Some(&schema),
        recite_compiler::validation::ProjectCompleteness::Complete,
    );

    assert_codes(&report, ["RECITE_VALIDATE022"]);
    assert_spans(&report, [(4, 4)]);
}

#[test]
fn reports_missing_required_inline_markup_closing_tag_on_opening_name() {
    let schema = markup_schema();
    let files = [lower(
        "dialogue/start.recite",
        concat!(":: start default\n", "> @ffee6p8\n", "  [slow]Hello\n",),
    )];

    let report = validate_inputs(
        files
            .iter()
            .map(recite_compiler::validation::ValidationInput::all_complete),
        Some(&schema),
        recite_compiler::validation::ProjectCompleteness::Complete,
    );

    assert_codes(&report, ["RECITE_VALIDATE024"]);
    assert_spans(&report, [(3, 4)]);
}

#[test]
fn reports_unexpected_inline_markup_closing_tag_on_closing_name() {
    let schema = markup_schema();
    let files = [lower(
        "dialogue/start.recite",
        concat!(":: start default\n", "> @ffee6p8\n", "  Hello[/slow]\n",),
    )];

    let report = validate_inputs(
        files
            .iter()
            .map(recite_compiler::validation::ValidationInput::all_complete),
        Some(&schema),
        recite_compiler::validation::ProjectCompleteness::Complete,
    );

    assert_codes(&report, ["RECITE_VALIDATE023"]);
    assert_spans(&report, [(3, 10)]);
}

#[test]
fn reports_mismatched_inline_markup_closing_tag_on_closing_name() {
    let schema = markup_schema();
    let files = [lower(
        "dialogue/start.recite",
        concat!(
            ":: start default\n",
            "> @vksazm3\n",
            "  [slow]Hello[/shake][/slow]\n",
        ),
    )];

    let report = validate_inputs(
        files
            .iter()
            .map(recite_compiler::validation::ValidationInput::all_complete),
        Some(&schema),
        recite_compiler::validation::ProjectCompleteness::Complete,
    );

    assert_codes(&report, ["RECITE_VALIDATE023"]);
    assert_spans(&report, [(3, 16)]);
}

#[test]
fn reports_nested_inline_markup_inside_non_nesting_tag() {
    let schema = markup_schema();
    let files = [lower(
        "dialogue/start.recite",
        concat!(
            ":: start default\n",
            "> @z9vg1gf\n",
            "  [shake]Hello [slow]there[/slow][/shake]\n",
        ),
    )];

    let report = validate_inputs(
        files
            .iter()
            .map(recite_compiler::validation::ValidationInput::all_complete),
        Some(&schema),
        recite_compiler::validation::ProjectCompleteness::Complete,
    );

    assert_codes(&report, ["RECITE_VALIDATE025"]);
    assert_spans(&report, [(3, 17)]);
}

#[test]
fn reports_closing_tag_for_standalone_inline_markup() {
    let schema = markup_schema();
    let files = [lower(
        "dialogue/start.recite",
        concat!(
            ":: start default\n",
            "> @jws2zpf\n",
            "  [pause]Wait[/pause]\n",
        ),
    )];

    let report = validate_inputs(
        files
            .iter()
            .map(recite_compiler::validation::ValidationInput::all_complete),
        Some(&schema),
        recite_compiler::validation::ProjectCompleteness::Complete,
    );

    assert_codes(&report, ["RECITE_VALIDATE023"]);
    assert_spans(&report, [(3, 16)]);
}

#[test]
fn skips_inline_markup_validation_without_schema_definitions() {
    let files = [lower(
        "dialogue/start.recite",
        concat!(
            ":: start default\n",
            "> @r7pbbb5\n",
            "  [ghost]Hello[/ghost]\n",
        ),
    )];

    let report = validate_source_files(&files);

    assert!(report.is_ok(), "schema-less markup should pass: {report:?}");
}

#[test]
fn explicit_schema_without_markup_definitions_reports_unknown_tags() {
    let schema = ProjectSchema::empty_v1();
    let files = [lower(
        "dialogue/start.recite",
        concat!(
            ":: start default\n",
            "> @hmnnx0e\n",
            "  [ghost]Hello[/ghost]\n",
        ),
    )];

    let report = validate_inputs(
        files
            .iter()
            .map(recite_compiler::validation::ValidationInput::all_complete),
        Some(&schema),
        recite_compiler::validation::ProjectCompleteness::Complete,
    );

    assert_codes(&report, ["RECITE_VALIDATE022", "RECITE_VALIDATE022"]);
    assert_spans(&report, [(3, 4), (3, 17)]);
}

/// What validation says about one line of text, as severity, code and column.
fn line_reports(text: &str, schema: &ProjectSchema) -> Vec<(DiagnosticSeverity, String, u32)> {
    let source = format!(":: start default\n> @c1qdb71\n  {text}\n");
    let files = [lower("dialogue/start.recite", &source)];
    validate_inputs(
        files
            .iter()
            .map(recite_compiler::validation::ValidationInput::all_complete),
        Some(schema),
        recite_compiler::validation::ProjectCompleteness::Complete,
    )
    .diagnostics
    .iter()
    .map(|diagnostic| {
        (
            diagnostic.severity,
            diagnostic.code.as_str().to_owned(),
            diagnostic.span.start.column(),
        )
    })
    .collect()
}

#[test]
fn a_tag_in_any_script_counts_when_the_schema_declares_it() {
    use DiagnosticSeverity::{Error, Hint, Warning};
    let mut schema = markup_schema();
    for name in ["強調", "café", "ज़ोर"] {
        schema
            .markup
            .insert(name.to_owned(), MarkupDefinition::new(true, true));
    }
    schema
        .markup
        .insert("間".to_owned(), MarkupDefinition::new(false, false));
    let report = |severity, code: &str, column| (severity, code.to_owned(), column);
    for (text, expected) in [
        ("[強調]待って[/強調]、[間]ほら。", vec![]),
        ("[ज़ोर]रुको![/ज़ोर]", vec![]),
        ("[強調]待って", vec![report(Error, "RECITE_VALIDATE024", 4)]),
        (
            "待って[/強調]",
            vec![report(Error, "RECITE_VALIDATE023", 8)],
        ),
        // Ordinary punctuation, which compiled before tags could have these names.
        ("[注]今日は休み。", vec![]),
        (
            "[太字]待って[/太字]",
            vec![report(Hint, "RECITE_VALIDATE062", 4)],
        ),
        (
            "[cafe\u{301}]Bonjour",
            vec![report(Warning, "RECITE_VALIDATE022", 4)],
        ),
        // The first letter is Cyrillic.
        (
            "[\u{455}low]Bonjour",
            vec![report(Warning, "RECITE_VALIDATE022", 4)],
        ),
        (r"\[太字\]待って\[/太字\]", vec![]),
    ] {
        assert_eq!(line_reports(text, &schema), expected, "{text}");
    }
}

#[test]
fn a_tag_problem_covers_only_the_name() {
    let source = ":: start default\n> @c1qdb71\n  [ज़ोरदार]रुको[/ज़ोरदार] [x]\n";
    let files = [lower("dialogue/start.recite", source)];
    let report = validate_inputs(
        files
            .iter()
            .map(recite_compiler::validation::ValidationInput::all_complete),
        Some(&markup_schema()),
        recite_compiler::validation::ProjectCompleteness::Complete,
    );
    let line = source.lines().nth(2).expect("the text");
    let covered = report.diagnostics.iter().map(|diagnostic| {
        let start = diagnostic.span.start.column() as usize;
        let end = diagnostic.span.end.expect("an end").column() as usize;
        line.chars()
            .skip(start - 1)
            .take(end + 1 - start)
            .collect::<String>()
    });
    let mut covered = covered.collect::<Vec<_>>();
    covered.sort();
    assert_eq!(covered, ["x", "ज़ोरदार"]);
}

#[test]
fn escaped_brackets_are_text() {
    let schema = markup_schema();
    assert_eq!(line_reports(r"He wrote \[sic] and \[slow\].", &schema), []);
    assert_eq!(line_reports(r"[slow]One \[ two[/slow]", &schema), []);
    assert_eq!(line_reports("He wrote [sic].", &schema).len(), 1);
}

#[test]
fn the_names_editors_highlight_are_names_the_compiler_accepts() {
    #[derive(serde::Deserialize)]
    struct Shared {
        names: Vec<String>,
        tags: Vec<String>,
        text: Vec<String>,
    }
    let shared = include_str!("../../../../fixtures/editor-parity/names.json");
    let shared = serde_json::from_str::<Shared>(shared).expect("shared names");
    let mut schema = ProjectSchema::empty_v1();
    for tag in &shared.tags {
        schema
            .markup
            .insert(tag.clone(), MarkupDefinition::new(true, true));
    }
    for name in &shared.names {
        assert!(recite_core::lexical::is_name(name), "{name}");
        assert!(recite_core::lexical::is_placeholder_name(name), "{name}");
    }
    for tag in &shared.tags {
        assert!(recite_core::lexical::is_name(tag), "{tag}");
        assert_eq!(line_reports(&format!("[{tag}]Wait[/{tag}]"), &schema), []);
        assert_eq!(
            line_reports(&format!("[{tag}]Wait"), &schema).len(),
            1,
            "{tag}"
        );
    }
    for text in &shared.text {
        assert_eq!(line_reports(text, &schema), [], "{text}");
    }
}
