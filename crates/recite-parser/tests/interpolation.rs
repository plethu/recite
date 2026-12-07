use recite_core::ast::{InterpolationType, Statement};
use recite_parser::parse;

#[test]
fn grouped_bindings_are_lowered_with_declared_types() {
    let source = concat!(
        ":: start default\n",
        "> bind=(name:string=$display) @ycxgk0k\n",
        "  Hello, {name}!\n",
        "-> END\n",
    );
    let lowered = parse("dialogue/interpolation.recite", source).lower_source_file();
    assert!(lowered.diagnostics.is_empty(), "{:?}", lowered.diagnostics);
    let Statement::Line(line) = &lowered.source_file.blocks[0].statements[0] else {
        panic!("expected line");
    };
    assert_eq!(line.interpolation_bindings[0].name, "name");
    assert_eq!(line.interpolation_bindings[0].value, "display");
    assert_eq!(
        line.interpolation_bindings[0].value_type,
        InterpolationType::String
    );
}

#[test]
fn malformed_grouped_binding_is_a_parse_diagnostic() {
    let source = concat!(
        ":: start default\n",
        "> bind=name=$display @ycxgk0k\n",
        "  Hello.\n",
        "-> END\n",
    );
    let lowered = parse("dialogue/interpolation.recite", source).lower_source_file();
    assert!(!lowered.diagnostics.is_empty());
}

#[test]
fn unsupported_interpolation_type_aliases_are_rejected_at_the_type_span() {
    for value_type in ["integer", "boolean"] {
        let source = format!(
            ":: start default\n> bind=(name:{value_type}=$display) @ycxgk0k\n  Hello.\n-> END\n"
        );
        let lowered = parse("dialogue/interpolation.recite", &source).lower_source_file();

        assert_eq!(lowered.diagnostics.len(), 1, "{value_type}");
        let diagnostic = &lowered.diagnostics[0];
        assert_eq!(diagnostic.code.as_str(), "RECITE_PARSE008");
        assert_eq!(diagnostic.span.start.line(), 2);
        assert_eq!(diagnostic.span.start.column(), 14);
        assert_eq!(
            diagnostic.span.end.map(|position| position.column()),
            Some(13 + u32::try_from(value_type.chars().count()).expect("in range"))
        );
    }
}

#[test]
fn canonical_interpolation_types_are_lowered_without_aliasing() {
    for (value_type, expected) in [
        ("string", InterpolationType::String),
        ("int", InterpolationType::Integer),
        ("float", InterpolationType::Float),
        ("bool", InterpolationType::Boolean),
    ] {
        let source = format!(
            ":: start default\n> bind=(value:{value_type}=$provided) @ycxgk0k\n  Hello, {{value}}.\n-> END\n"
        );
        let lowered = parse("dialogue/interpolation.recite", &source).lower_source_file();

        assert!(lowered.diagnostics.is_empty(), "{value_type}");
        let Statement::Line(line) = &lowered.source_file.blocks[0].statements[0] else {
            panic!("expected line");
        };
        assert_eq!(line.interpolation_bindings[0].value_type, expected);
    }
}

#[test]
fn plural_continuation_is_lowered_as_its_own_source_text() {
    let source = concat!(
        ":: start default\n",
        "> bind=(count:int=$remaining) @ycxgk0k\n",
        "  You have one letter.\n",
        "  | You have {count} letters.\n",
        "-> END\n",
    );
    let lowered = parse("dialogue/plural.recite", source).lower_source_file();
    assert!(lowered.diagnostics.is_empty(), "{:?}", lowered.diagnostics);
    let Statement::Line(line) = &lowered.source_file.blocks[0].statements[0] else {
        panic!("expected line");
    };
    assert_eq!(line.source_text.text, "You have one letter.");
    assert_eq!(
        line.plural_source_text
            .as_ref()
            .map(|text| text.text.as_str()),
        Some("You have {count} letters.")
    );
    assert_eq!(
        line.plural_source_text
            .as_ref()
            .map(|text| text.span.start.line()),
        Some(4)
    );
    assert_eq!(
        line.plural_source_text
            .as_ref()
            .map(|text| text.span.start.column()),
        Some(5)
    );
}

#[test]
fn pipe_on_a_choice_remains_prose() {
    let source = concat!(
        ":: start default\n",
        "? @va0w2vn\n",
        "  A choice.\n",
        "  | Starting with a pipe.\n",
        "  -> END\n",
    );
    let lowered = parse("dialogue/pipe.recite", source).lower_source_file();
    assert!(lowered.diagnostics.is_empty(), "{:?}", lowered.diagnostics);
    let Statement::Choice(choice) = &lowered.source_file.blocks[0].statements[0] else {
        panic!("expected choice");
    };
    assert_eq!(
        choice.source_text.text,
        "A choice.\n| Starting with a pipe."
    );
}

/// Lowers one dialogue line whose body breaks the plural shape, returning
/// its singular and plural text and where each `PARSE020` points.
fn misplaced_plural(body: &str) -> (String, Option<String>, Vec<(u32, u32)>) {
    let source =
        format!(":: start default\n> bind=(count:int=$remaining) @ycxgk0k\n{body}-> END\n");
    let lowered = parse("dialogue/plural-shape.recite", &source).lower_source_file();
    let Statement::Line(line) = &lowered.source_file.blocks[0].statements[0] else {
        panic!("expected line");
    };
    let spans = lowered
        .diagnostics
        .iter()
        .map(|diagnostic| {
            assert_eq!(diagnostic.code.as_str(), "RECITE_PARSE020");
            (diagnostic.span.start.line(), diagnostic.span.start.column())
        })
        .collect();
    let plural = line
        .plural_source_text
        .as_ref()
        .map(|text| text.text.clone());
    (line.source_text.text.clone(), plural, spans)
}

#[test]
fn prose_after_a_plural_form_is_not_joined_to_the_singular() {
    assert_eq!(
        misplaced_plural("  One letter.\n  | {count} letters.\n  More letters.\n"),
        (
            "One letter.".to_owned(),
            Some("{count} letters.".to_owned()),
            vec![(5, 3)]
        )
    );
}

#[test]
fn a_second_plural_form_is_not_joined_to_the_singular() {
    assert_eq!(
        misplaced_plural("  One letter.\n  | {count} letters.\n  | Many letters.\n"),
        (
            "One letter.".to_owned(),
            Some("{count} letters.".to_owned()),
            vec![(5, 3)]
        )
    );
}

#[test]
fn a_pipe_line_away_from_the_first_body_line_is_not_read_as_prose() {
    for (body, singular, line) in [
        ("  | {count} letters.\n", "", 3),
        (
            "  One letter.\n  Still one.\n  | {count} letters.\n",
            "One letter.\nStill one.",
            5,
        ),
        ("  One letter.\n\n  | {count} letters.\n", "One letter.", 5),
    ] {
        assert_eq!(
            misplaced_plural(body),
            (singular.to_owned(), None, vec![(line, 3)]),
            "{body:?}"
        );
    }
}
