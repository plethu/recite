use recite_core::{
    AvailabilityReasonId,
    ast::{
        Argument, CallArgument, ChoiceAvailabilityReasonOverride, ChoiceAvailabilityRequirement,
        ChoiceVisibility, Comment, ConditionCall, ConditionExpression, Divert, Effect, EffectMode,
        IfBranch, InterpolationBinding, InterpolationType, LineInterpolation, MatchArm,
        MatchBranch, MatchPattern,
    },
};

use super::super::*;

#[test]
fn relocated_ast_reports_every_span_owner_at_its_original_position() {
    let mut source = nested_source();
    let initial = validate_source_files(&[source.clone()]);
    assert_codes(&initial, ["RECITE_VALIDATE040"]);
    assert_eq!(initial.diagnostics[0].span, at(15));

    source.path = "dialogue/relocated.recite".to_owned();
    let report = validate_source_files(&[source]);
    let expected = [
        (1, "block"),
        (2, "comment"),
        (3, "line"),
        (4, "line-source-text"),
        (5, "choice"),
        (6, "choice-source-text"),
        (7, "choice-availability-requirement"),
        (8, "condition-expression"),
        (9, "condition-call"),
        (10, "condition-function"),
        (11, "condition-argument"),
        (12, "condition-expression"),
        (13, "choice-availability-reason"),
        (14, "choice-availability-reason-id"),
        (15, "choice-availability-reason-arguments"),
        (16, "choice-target"),
        (17, "divert"),
        (18, "if-branch"),
        (19, "condition-expression"),
        (20, "condition-call"),
        (21, "match-branch"),
        (22, "condition-call"),
        (23, "match-arm"),
        (24, "match-arm-pattern"),
        (25, "effect"),
        (26, "effect-mode"),
        (27, "effect-function"),
        (28, "effect-call"),
        (29, "effect-argument"),
        (30, "plural-source-text"),
        (31, "metadata-entry"),
        (32, "metadata-key"),
        (33, "metadata-value"),
    ];
    assert_eq!(report.diagnostics.len(), expected.len() + 1);
    let span_diagnostics = report
        .diagnostics
        .iter()
        .filter(|diagnostic| diagnostic.code.as_str() == "RECITE_VALIDATE008")
        .collect::<Vec<_>>();
    assert_eq!(span_diagnostics.len(), expected.len());
    for (diagnostic, (line, owner)) in span_diagnostics.into_iter().zip(expected) {
        assert_eq!(diagnostic.span, at(line));
        super::assert_presentation(diagnostic, "diagnostic-validate-008-file", owner);
        assert_eq!(
            diagnostic.message,
            format!(
                "invalid source span for {}: span file does not match source file",
                owner.replace('-', " ")
            )
        );
    }
    assert_eq!(
        report
            .diagnostics
            .iter()
            .filter(|diagnostic| diagnostic.code.as_str() != "RECITE_VALIDATE008")
            .collect::<Vec<_>>(),
        initial.diagnostics.iter().collect::<Vec<_>>()
    );
}

fn at(line: u32) -> SourceSpan {
    span_range("dialogue/source.recite", line, 2, line, 7)
}

fn player_argument(span: SourceSpan) -> CallArgument {
    CallArgument::from(Argument::identifier("player")).with_value_span(span)
}

fn nested_source() -> SourceFile {
    let requirement = ConditionExpression::grouped(
        ConditionExpression::not(
            ConditionExpression::Call(
                ConditionCall::new("ready", vec![player_argument(at(11))], at(9))
                    .with_function_span(at(10)),
            ),
            at(12),
        ),
        at(8),
    );
    let choice = Choice::new(
        Some(ChoiceId::new("rthh7ab").expect("valid choice ID")),
        SourceText::new("Ask.", at(6)),
        at(5),
    )
    .with_availability_requirement(ChoiceAvailabilityRequirement::new(requirement, at(7)))
    .with_availability_reason_override(
        ChoiceAvailabilityReasonOverride::new(
            AvailabilityReasonId::new("not_ready").expect("valid reason ID"),
            at(13),
            at(14),
        )
        .with_argument_span(at(15)),
    )
    .with_target(ChoiceTarget::new(DivertTarget::End, at(16)));
    let line = Line::new(
        Some(LineId::new("ffee6p8").expect("valid line ID")),
        SourceText::new("One item.", at(4)),
        at(3),
    )
    .with_plural_source_text(SourceText::new("{count} items.", at(30)))
    .with_interpolation(LineInterpolation::Bound {
        bindings: vec![InterpolationBinding::new(
            "count",
            "remaining",
            InterpolationType::Integer,
        )],
        fields: Vec::new(),
    })
    .with_statements(vec![Statement::Choice(choice)]);
    let effect = Effect::new(
        EffectMode::Immediate,
        "record",
        vec![player_argument(at(29))],
        at(25),
    )
    .with_source_spans(at(26), at(28), at(27));
    let branch = IfBranch::new(
        ConditionExpression::and(
            vec![ConditionExpression::call("ready", Vec::new(), at(20))],
            at(19),
        ),
        vec![Statement::Match(MatchBranch::new(
            ConditionCall::new("phase", Vec::new(), at(22)),
            vec![
                MatchArm::new(
                    MatchPattern::Wildcard,
                    vec![Statement::Effect(effect)],
                    at(23),
                )
                .with_pattern_span(at(24)),
            ],
            at(21),
        ))],
        at(18),
    )
    .with_else_statements(vec![Statement::Divert(Divert::new(
        DivertTarget::End,
        at(17),
    ))]);
    SourceFile::new(
        "dialogue/source.recite",
        vec![
            Block::new(
                BlockId::new("start").expect("valid block ID"),
                vec![
                    Statement::Comment(Comment::new("Source note", at(2))),
                    Statement::Line(line),
                    Statement::If(branch),
                ],
                at(1),
            )
            .with_default(true)
            .with_metadata(SourceMetadata::from_entries(vec![
                SourceMetadataEntry::new("mood", SourceMetadataScalar::Symbol("calm".to_owned()))
                    .with_source_span(at(31))
                    .with_key_value_spans(at(32), Some(at(33))),
            ])),
        ],
    )
}

#[test]
fn validates_visibility_and_interleaved_comment_span_owners() {
    let mut source = lower(
        "dialogue/source.recite",
        concat!(
            ":: start default\n",
            "? show_if=(ready()) @c_a\n  Go.\n  -> END\n",
            "# between choices\n",
            "? otherwise @c_b\n  Wait.\n  -> END\n",
        ),
    );
    let [
        Statement::Choice(guard),
        Statement::Comment(comment),
        Statement::Choice(fallback),
    ] = source.blocks[0].statements.as_mut_slice()
    else {
        panic!("expected a guard, comment and fallback");
    };
    let ChoiceVisibility::ShowIf { span, .. } = &mut guard.visibility else {
        panic!("expected a visibility guard");
    };
    *span = span_range("dialogue/source.recite", 2, 8, 2, 3);
    comment.span = span_range("dialogue/source.recite", 5, 8, 5, 3);
    fallback.visibility = ChoiceVisibility::Otherwise {
        span: span_range("dialogue/other.recite", 6, 3, 6, 11),
    };

    let report = validate_source_files(&[source]);
    assert_codes(
        &report,
        [
            "RECITE_VALIDATE008",
            "RECITE_VALIDATE063",
            "RECITE_VALIDATE008",
            "RECITE_VALIDATE063",
            "RECITE_VALIDATE008",
        ],
    );
    for (index, variant, owner) in [
        (0, "diagnostic-validate-008-file", "choice-visibility"),
        (2, "diagnostic-validate-008-order", "choice-visibility"),
        (4, "diagnostic-validate-008-order", "comment"),
    ] {
        super::assert_presentation(&report.diagnostics[index], variant, owner);
    }
}

#[test]
fn validates_guard_expression_depth_and_non_finite_arguments() {
    let mut source = lower(
        "dialogue/source.recite",
        concat!(
            ":: start default\n",
            "? show_if=(deep()) requires=(ready()) @c_a\n  Go.\n  -> END\n",
            "? show_if=(finite()) @c_b\n  Wait.\n  -> END\n",
            "? otherwise @c_c\n  Stay.\n  -> END\n",
        ),
    );
    let [Statement::Choice(deep), Statement::Choice(finite), _] =
        source.blocks[0].statements.as_mut_slice()
    else {
        panic!("expected three choices");
    };
    let call = ConditionExpression::call("deep", Vec::new(), at(2));
    let condition = (0..=recite_core::compiled::MAX_COMPILED_CONDITION_DEPTH)
        .fold(call, |inner, _| ConditionExpression::not(inner, at(2)));
    deep.visibility = ChoiceVisibility::ShowIf {
        condition,
        span: at(2),
    };
    let argument = CallArgument::from(Argument::from(recite_core::ScalarValue::Float(f64::NAN)));
    finite.visibility = ChoiceVisibility::ShowIf {
        condition: ConditionExpression::call("finite", vec![argument], at(5)),
        span: at(5),
    };
    let report = validate_source_files(&[source]);
    assert_codes(
        &report,
        [
            "RECITE_VALIDATE050",
            "RECITE_VALIDATE063",
            "RECITE_VALIDATE016",
            "RECITE_VALIDATE063",
            "RECITE_VALIDATE063",
        ],
    );
}
