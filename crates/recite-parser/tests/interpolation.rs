use recite_core::ast::{
    ChoiceInterpolation, InterpolationBinding, InterpolationType, LineInterpolation,
    SourceMetadataScalar, SourceMetadataValue, Statement,
};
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
    assert_eq!(lowered.diagnostics, []);
    let Statement::Line(line) = &lowered.source_file.blocks[0].statements[0] else {
        panic!("expected line");
    };
    assert_eq!(line.interpolation_bindings(None)[0].name, "name");
    assert_eq!(line.interpolation_bindings(None)[0].value, "display");
    assert_eq!(
        line.interpolation_bindings(None)[0].value_type,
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
    assert_ne!(lowered.diagnostics, []);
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
        assert_eq!(line.interpolation_bindings(None)[0].value_type, expected);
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
    assert_eq!(lowered.diagnostics, []);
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
    assert_eq!(lowered.diagnostics, []);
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

fn lower_first_statement(source: &str) -> (Statement, Vec<(String, String)>) {
    let lowered = parse("dialogue/inputs.recite", source).lower_source_file();
    let diagnostics = lowered
        .diagnostics
        .iter()
        .map(|diagnostic| {
            let presentation = diagnostic.presentation.as_ref().expect("presentation");
            (
                presentation.id().as_str().to_owned(),
                format!(
                    "{}:{}",
                    diagnostic.span.start.line(),
                    diagnostic.span.start.column()
                ),
            )
        })
        .collect();
    let statement = lowered.source_file.blocks[0].statements[0].clone();
    (statement, diagnostics)
}

#[test]
fn a_line_without_bind_reads_inputs_and_plural_names_one() {
    let (statement, diagnostics) = lower_first_statement(
        ":: start default\n> plural=remaining @rthh7ab\n  One letter.\n  | {remaining} letters.\n",
    );
    assert_eq!(diagnostics, []);
    let Statement::Line(line) = statement else {
        panic!("expected line");
    };
    let LineInterpolation::Inputs {
        plural: Some(plural),
    } = &line.interpolation
    else {
        panic!("expected a plural input: {:?}", line.interpolation);
    };
    assert_eq!(plural.name, "remaining");
    assert_eq!(
        (
            plural.extent.start.column(),
            plural.extent.end.map(|end| end.column())
        ),
        (10, Some(18))
    );
    assert_eq!(
        line.interpolation_bindings(None),
        [
            InterpolationBinding::new("remaining", "remaining", InterpolationType::Integer),
            InterpolationBinding::new("count", "remaining", InterpolationType::Integer),
        ]
    );
}

#[test]
fn a_bound_plural_line_keeps_plural_metadata_in_header_order() {
    for header in [
        "tone=plain plural=n beat=last bind=(count:int=$n)",
        "tone=plain bind=(count:int=$n) plural=n beat=last",
    ] {
        let source = format!(":: start default\n> {header} @rthh7ab\n  One.\n  | {{count}}.\n");
        let (statement, diagnostics) = lower_first_statement(&source);
        assert_eq!(diagnostics, []);
        let Statement::Line(line) = statement else {
            panic!("expected line");
        };
        assert!(matches!(
            line.interpolation,
            LineInterpolation::Bound { .. }
        ));
        assert_eq!(line.source_id.stable_id().unwrap().as_str(), "rthh7ab");
        assert_eq!(
            line.metadata
                .iter()
                .map(|entry| entry.key.as_str())
                .collect::<Vec<_>>(),
            ["tone", "plural", "beat"]
        );
        assert_eq!(
            line.metadata.as_slice()[1].value,
            SourceMetadataScalar::Symbol("n".to_owned()).into()
        );
    }
}

#[test]
fn a_single_form_line_keeps_typed_plural_metadata() {
    let (statement, diagnostics) =
        lower_first_statement(":: start default\n> plural=[n, 2, true] @rthh7ab\n  One.\n");
    assert_eq!(diagnostics, []);
    let Statement::Line(line) = statement else {
        panic!("expected line");
    };
    assert!(matches!(
        line.interpolation,
        LineInterpolation::Inputs { plural: None }
    ));
    assert_eq!(line.source_id.stable_id().unwrap().as_str(), "rthh7ab");
    assert_eq!(line.metadata.as_slice()[0].key, "plural");
    assert_eq!(
        line.metadata.as_slice()[0].value,
        SourceMetadataValue::Array(vec![
            SourceMetadataScalar::Symbol("n".to_owned()),
            SourceMetadataScalar::Integer(2),
            SourceMetadataScalar::Bool(true),
        ])
    );
}

#[test]
fn a_choice_keeps_typed_plural_metadata() {
    let (statement, diagnostics) =
        lower_first_statement(":: start default\n? plural=1.5 @rthh7ab\n  Take {n}.\n  -> END\n");
    assert_eq!(diagnostics, []);
    let Statement::Choice(choice) = statement else {
        panic!("expected choice");
    };
    assert!(matches!(choice.interpolation, ChoiceInterpolation::Inputs));
    assert_eq!(choice.source_id.stable_id().unwrap().as_str(), "rthh7ab");
    assert_eq!(choice.metadata.as_slice()[0].key, "plural");
    assert_eq!(
        choice.metadata.as_slice()[0].value,
        SourceMetadataScalar::Float(1.5).into()
    );
}

#[test]
fn a_plural_value_must_be_one_input_name() {
    for header in ["plural=Remaining", "plural=a plural=b"] {
        let source = format!(":: start default\n> {header} @rthh7ab\n  One.\n  | Many.\n");
        let (_, diagnostics) = lower_first_statement(&source);
        assert_eq!(
            diagnostics
                .iter()
                .map(|(id, _)| id.as_str())
                .collect::<Vec<_>>(),
            ["diagnostic-parse-008"],
            "{header}"
        );
    }
}

#[test]
fn a_bound_header_keeps_where_each_bind_field_sits() {
    let source = concat!(
        ":: start default\n",
        "> speaker=rhea bind=(name:string=$name) bind=(ready:bool=$ready) @ycxgk0k\n",
        "  {name} is {ready}.\n",
        "-> END\n",
    );
    let lowered = parse("dialogue/interpolation.recite", source).lower_source_file();
    assert_eq!(lowered.diagnostics, []);
    let Statement::Line(line) = &lowered.source_file.blocks[0].statements[0] else {
        panic!("expected line");
    };
    let LineInterpolation::Bound { fields, .. } = &line.interpolation else {
        panic!("expected bound interpolation");
    };
    let columns = fields
        .iter()
        .map(|field| (field.start.column(), field.end.map(|end| end.column())))
        .collect::<Vec<_>>();
    assert_eq!(columns, [(16, Some(39)), (41, Some(64))]);
}
