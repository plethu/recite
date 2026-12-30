use recite_core::{SourceRecoveryClass, SourceSpan, ast::ChoiceVisibility};

use super::*;

fn span_text(header: &str, span: &SourceSpan) -> String {
    let start = span.start.column() as usize;
    let len = span.end.map_or(0, |end| end.column() as usize + 1 - start);
    header.chars().skip(start - 1).take(len).collect()
}

#[test]
fn visibility_lowering_preserves_attached_and_standalone_choices() {
    let header = r#"? show_if=(connaît(objet="鍵") && !忘れた()) requires=(ouvre()) reason=clé topic=秘密 show_if=n @c_secret"#;
    let source = format!(
        ":: accueil default\n{header}\n  Ouvrir la porte.\n  -> END\n> @l_prompt\n  こんにちは。\n  ? otherwise otherwise=on @c_else\n    À plus tard.\n    -> END\n"
    );
    let lowered = lower(&source);
    assert_eq!(lowered.diagnostics, []);
    let block = single_block(&lowered);
    let guarded = choice_statement(block, 0);
    let ChoiceVisibility::ShowIf { condition, span } = &guarded.visibility else {
        panic!("expected a visibility condition");
    };
    let ConditionExpression::Grouped(group) = condition else {
        panic!("expected the outer group");
    };
    assert!(matches!(*group.expression, ConditionExpression::And(_)));
    assert_eq!(
        span_text(header, span),
        r#"show_if=(connaît(objet="鍵") && !忘れた())"#
    );
    assert_eq!(
        span_text(header, condition.span()),
        r#"(connaît(objet="鍵") && !忘れた())"#
    );
    assert_eq!(guarded.id.as_ref().unwrap().as_str(), "c_secret");
    assert_eq!(guarded.source_text.text, "Ouvrir la porte.");
    assert_eq!(guarded.target.as_ref().unwrap().target, DivertTarget::End);
    assert_eq!(guarded.metadata.len(), 2);
    assert_eq!(
        guarded.metadata.iter().next().unwrap().key.as_str(),
        "topic"
    );
    let requirement = guarded.availability_requirement.as_ref().unwrap();
    assert_eq!(span_text(header, &requirement.span), "requires=(ouvre())");
    let reason = guarded.availability_reason_override.as_ref().unwrap();
    assert_eq!(span_text(header, &reason.span), "reason=clé");

    let fallback = nested_choice(line_statement(block, 1), 0);
    let ChoiceVisibility::Otherwise { span } = &fallback.visibility else {
        panic!("expected a fallback choice");
    };
    assert_eq!(
        span_text("  ? otherwise otherwise=on @c_else", span),
        "otherwise"
    );
    assert_eq!(
        fallback.metadata.iter().next().unwrap().key.as_str(),
        "otherwise"
    );
    assert_eq!(fallback.id.as_ref().unwrap().as_str(), "c_else");
    assert_eq!(fallback.source_text.text, "À plus tard.");
    assert_eq!(fallback.target.as_ref().unwrap().target, DivertTarget::End);
}

#[test]
fn otherwise_amid_header_prose_keeps_the_prose_diagnostic() {
    let lowered = lower(":: start default\n? say otherwise hello @c_go\n  Go.\n  -> END\n");
    assert_diagnostic_codes(&lowered, ["RECITE_PARSE019"]);
    assert_eq!(
        span_text("? say otherwise hello @c_go", &lowered.diagnostics[0].span),
        "say otherwise hello"
    );
    assert_eq!(
        choice_statement(single_block(&lowered), 0).visibility,
        ChoiceVisibility::Always
    );
}

#[test]
fn malformed_and_conflicting_visibility_reports_the_offending_fields() {
    for (header, expected, recovery_class) in [
        (
            "? otherwise otherwise @c_go",
            vec!["otherwise"],
            SourceRecoveryClass::Metadata,
        ),
        (
            "? show_if=(a()) show_if=(b()) @c_go",
            vec!["show_if"],
            SourceRecoveryClass::Metadata,
        ),
        (
            "? show_if=(a()) otherwise @c_go",
            vec!["otherwise"],
            SourceRecoveryClass::Metadata,
        ),
        (
            "? otherwise show_if=(a()) @c_go",
            vec!["show_if"],
            SourceRecoveryClass::Metadata,
        ),
        (
            "? show_if=(a)&&(b()) show_if=(b()) @c_go",
            vec![")", "show_if"],
            SourceRecoveryClass::ConditionFunctions,
        ),
        (
            "? show_if=(a)&&(b()) otherwise @c_go",
            vec![")", "otherwise"],
            SourceRecoveryClass::ConditionFunctions,
        ),
        (
            "? otherwise show_if=(a) @c_go",
            vec!["show_if", ")"],
            SourceRecoveryClass::ConditionFunctions,
        ),
        (
            "? show_if=(a())&&(b()) @c_go",
            vec!["&&"],
            SourceRecoveryClass::ConditionFunctions,
        ),
        (
            "? show_if=(a()",
            vec![""],
            SourceRecoveryClass::ConditionFunctions,
        ),
        (
            "? requires=(a) requires=(b()) reason=hint) reason=hint @c_go",
            vec![")", "requires", "hint)", "reason"],
            SourceRecoveryClass::ConditionFunctions,
        ),
    ] {
        let lowered = lower(&format!(":: start default\n{header}\n  Go.\n  -> END\n"));
        let actual: Vec<_> = lowered
            .diagnostics
            .iter()
            .map(|d| span_text(header, &d.span))
            .collect();
        assert_eq!(actual, expected, "{header}");
        assert!(!lowered.recovery.is_complete(recovery_class), "{header}");
        if header.starts_with("? otherwise otherwise") {
            assert_eq!(lowered.diagnostics[0].span.start.column(), 13);
        }
    }
}
