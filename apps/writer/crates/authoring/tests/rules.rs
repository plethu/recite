use recite_writer_model::{Document, RuleExpression, View, Workbench};
type TestResult = Result<(), Box<dyn std::error::Error>>;
const SOURCE: &str = ":: start default\n> @ffee6p8\n  Hello.\n? requires=(standing(3) and (has_key(gate) or has_permit(courier))) @rthh7ab\n  Let me through.\n  -> accepted\n:: accepted\n! immediate play_sfx(gate_latch)\n# Keep this comment.\n! blocking mark_map(floodgate)\n-> END\n";

#[test]
fn requirement_envelopes_keep_negation_calls_and_adjacent_attributes_valid() -> TestResult {
    for requirement in ["", " requires=(ready())"] {
        let source = format!(
            "# Keep authored spacing.\n:: start default\n?{requirement} reason=closed_gate @rthh7ab\n  Continue.\n  -> END\n"
        );
        let mut model = Workbench::new(&source)?;
        model.select(View::Source)?;
        let call = RuleExpression::Call {
            function: "ready".into(),
            arguments: vec![],
        };
        for (condition, value) in [
            (
                RuleExpression::Not(Box::new(call.clone())),
                "(not (ready()))",
            ),
            (call, "(ready())"),
        ] {
            let mut rules = model.document().reply_rules("rthh7ab")?;
            rules.condition = Some(condition);
            let expected = rules.source()?;
            let header = if requirement.is_empty() {
                format!("? reason=closed_gate requires={value} @rthh7ab")
            } else {
                format!("? requires={value} reason=closed_gate @rthh7ab")
            };
            assert!(expected.lines().any(|line| line == header));
            assert!(expected.starts_with("# Keep authored spacing.\n"));
            model.set_draft(expected.clone());
            model.apply_reply_rules(&rules)?;
            assert_eq!(model.document().source(), expected);
            let reprojected = model.document().reply_rules("rthh7ab")?;
            assert_eq!(
                reprojected.source()?,
                expected,
                "reprojection must not add grouping"
            );
            assert!(matches!(
                reprojected.condition,
                Some(RuleExpression::Group(_))
            ));
        }
        assert!(model.document().source().contains("requires=(ready())"));
        model.undo()?;
        assert!(
            model
                .document()
                .source()
                .contains("requires=(not (ready()))")
        );
        model.undo()?;
        assert_eq!(model.document().source(), source);
    }
    Ok(())
}

#[test]
fn unchanged_rules_are_byte_identical_and_edits_are_one_undo() -> TestResult {
    let mut model = Workbench::new(SOURCE)?;
    let mut rules = model.document().reply_rules("rthh7ab")?;
    assert_eq!(rules.source()?, SOURCE);
    let Some(RuleExpression::Group(inner)) = &mut rules.condition else {
        return Err("outer group".into());
    };
    let RuleExpression::All(items) = inner.as_mut() else {
        return Err("all group".into());
    };
    let RuleExpression::Call { arguments, .. } = &mut items[0] else {
        return Err("condition call".into());
    };
    arguments[0].value = "5".into();
    rules.effects[0].arguments[0].value = "bell".into();
    let edited = rules.source()?;
    assert!(edited.contains("standing(5)"));
    assert!(edited.contains("! immediate play_sfx(bell)\n# Keep this comment.\n"));
    assert!(edited.contains("@rthh7ab"));
    model.select(View::Source)?;
    model.set_draft(edited.clone());
    model.apply_reply_rules(&rules)?;
    assert_eq!(model.document().source(), edited);
    model.undo()?;
    assert_eq!(model.document().source(), SOURCE);
    Ok(())
}

#[test]
fn invalid_argument_draft_is_preserved_and_not_applied() -> TestResult {
    let mut model = Workbench::new(SOURCE)?;
    let mut rules = model.document().reply_rules("rthh7ab")?;
    let Some(RuleExpression::Group(inner)) = &mut rules.condition else {
        return Err("outer group".into());
    };
    let RuleExpression::All(items) = inner.as_mut() else {
        return Err("all group".into());
    };
    let RuleExpression::Call { arguments, .. } = &mut items[0] else {
        return Err("condition call".into());
    };
    arguments[0].value = "-".into();
    model.select(View::Source)?;
    model.set_draft(rules.source()?);
    assert!(model.apply_reply_rules(&rules).is_err());
    assert!(model.draft().contains("standing(-)"));
    assert_eq!(model.document().source(), SOURCE);
    Ok(())
}

#[test]
fn stale_rules_do_not_replace_new_source() -> TestResult {
    let mut doc = Document::new(SOURCE)?;
    let rules = doc.reply_rules("rthh7ab")?;
    doc.replace_source(doc.revision(), SOURCE.replace("Hello.", "Hello again."))?;
    assert!(rules.validate(&doc).is_err());
    Ok(())
}

#[test]
fn effects_reorder_without_moving_comments_or_changing_ids() -> TestResult {
    let model = Workbench::new(SOURCE)?;
    let mut rules = model.document().reply_rules("rthh7ab")?;
    assert!(rules.effect_order_editable);
    rules.effects.swap(0, 1);
    let source = rules.source()?;
    assert!(source.contains(
        "! blocking mark_map(floodgate)\n# Keep this comment.\n! immediate play_sfx(gate_latch)"
    ));
    rules.validate(model.document())?;
    Ok(())
}

#[test]
fn unicode_string_edits_preserve_crlf_and_escape_literals() -> TestResult {
    let source = SOURCE
        .replace("play_sfx(gate_latch)", "play_sfx(\"cloch 🔔\")")
        .replace('\n', "\r\n");
    let document = Document::new(source.clone())?;
    let mut rules = document.reply_rules("rthh7ab")?;
    rules.effects[0].arguments[0].value = "\"ding\"\n\\dong".into();
    let edited = rules.validate(&document)?;
    assert!(edited.contains("play_sfx(\"\\\"ding\\\"\\n\\\\dong\")\r\n"));
    assert_eq!(
        edited.matches("\r\n").count(),
        source.matches("\r\n").count()
    );
    let reloaded = Document::new(edited)?.reply_rules("rthh7ab")?;
    assert_eq!(reloaded.effects[0].arguments[0].value, "\"ding\"\n\\dong");
    Ok(())
}

#[test]
fn adding_an_existing_error_cannot_hide_behind_its_original_diagnostic() -> TestResult {
    let document = Document::in_project(
        recite_core::DocumentKey::new("test.recite")?,
        SOURCE,
        recite_writer_model::ProjectContext {
            schema: Some(recite_core::schema::ProjectSchema::empty_v1()),
            documents: vec![],
            ..Default::default()
        },
    )?;
    let mut rules = document.reply_rules("rthh7ab")?;
    rules.effects.push(rules.effects[0].clone());
    assert!(rules.validate(&document).is_err());
    Ok(())
}

#[test]
fn other_branch_statements_prevent_effect_reordering() -> TestResult {
    let source = SOURCE.replace("# Keep this comment.", "> @bqyvpqq\n  Wait.");
    let document = Document::new(source.clone())?;
    let mut rules = document.reply_rules("rthh7ab")?;
    assert!(!rules.effect_order_editable);
    assert_eq!(rules.source()?, source);
    rules.effects.swap(0, 1);
    assert!(rules.source().is_err());
    Ok(())
}

#[test]
fn schema_choices_additions_and_delivery_are_validated() -> TestResult {
    use recite_core::{
        DocumentKey, ast::EffectMode, schema::ConditionDefinition, schema::EffectDefinition,
        schema::ParameterDefinition, schema::ProjectSchema, schema::RegistryDefinition,
        schema::SchemaTypeRef,
    };
    let mut schema = ProjectSchema::empty_v1();
    schema.registries.insert(
        "places".into(),
        RegistryDefinition::new(["gate".into(), "station".into()].into()),
    );
    let parameter = ParameterDefinition::new("place", SchemaTypeRef::Registry("places".into()));
    let mut visited = ConditionDefinition::default();
    visited.params = vec![parameter.clone()];
    schema.conditions.insert("visited".into(), visited);
    let mut visit = EffectDefinition::new([EffectMode::Blocking].into());
    visit.params = vec![parameter];
    schema.effects.insert("visit".into(), visit);
    let source = ":: start default\n> @ffee6p8\n  Hello.\n? @rthh7ab\n  Go.\n  -> accepted\n:: accepted\n-> END\n";
    let document = Document::in_project(
        DocumentKey::new("test.recite")?,
        source,
        recite_writer_model::ProjectContext {
            schema: Some(schema),
            documents: vec![],
            ..Default::default()
        },
    )?;
    let mut rules = document.reply_rules("rthh7ab")?;
    rules.condition = Some(rules.available_conditions[0].clone());
    rules.effects.push(rules.available_effects[0].clone());
    let edited = rules.validate(&document)?;
    assert!(edited.contains("requires=(visited(gate))"));
    assert!(edited.contains("! blocking visit(gate)\n-> END"));
    assert_eq!(rules.effects[0].arguments[0].choices, ["gate", "station"]);
    rules.effects[0].arguments[0].value = "unknown".into();
    assert!(rules.validate(&document).is_err());
    rules.effects[0].arguments[0].value = "station".into();
    rules.effects[0].mode = EffectMode::Immediate;
    assert!(rules.validate(&document).is_err());
    rules.effects[0].mode = EffectMode::Blocking;
    rules.validate(&document)?;
    rules.condition = None;
    rules.effects.clear();
    assert_eq!(rules.source()?, source);
    Ok(())
}

#[test]
fn argument_names_survive_edits_and_new_calls_name_arguments_of_one_type() -> TestResult {
    let schema = recite_core::schema::load_schema_manifest_str(
        "schema.json",
        r#"{"schema_version":1,"conditions":{"near":{"params":[{"name":"from","type":"int"},{"name":"to","type":"int"}]}},"effects":{"move":{"modes":["blocking"],"params":[{"name":"who","type":"string"},{"name":"x","type":"int"},{"name":"y","type":"int"}]}}}"#,
    )
    .schema;
    let document = Document::in_project(
        recite_core::DocumentKey::new("test.recite")?,
        ":: start default\n? requires=(near(to=2, from=1)) @rthh7ab\n  Go.\n  -> accepted\n:: accepted\n! blocking move(\"rhea\", y=4, x=3)\n-> END\n",
        recite_writer_model::ProjectContext {
            schema,
            documents: vec![],
            ..Default::default()
        },
    )?;
    let mut rules = document.reply_rules("rthh7ab")?;
    let Some(RuleExpression::Group(inner)) = &mut rules.condition else {
        return Err("outer group".into());
    };
    let RuleExpression::Call { arguments, .. } = inner.as_mut() else {
        return Err("call".into());
    };
    assert_eq!(arguments[0].label, "to");
    arguments[0].value = "5".into();
    assert_eq!(rules.effects[0].arguments[1].label, "y");
    rules.effects[0].arguments[1].value = "6".into();
    rules.effects.push(rules.available_effects[0].clone());

    let edited = rules.validate(&document)?;
    assert!(edited.contains("requires=(near(to=5, from=1))"), "{edited}");
    assert!(
        edited.contains("move(\"rhea\", y=6, x=3)\n! blocking move(\"\", x=0, y=0)\n"),
        "{edited}"
    );
    Ok(())
}

#[test]
fn editing_a_rule_argument_keeps_authored_operator_spellings() -> TestResult {
    let source = SOURCE.replace(
        "(standing(3) and (has_key(gate) or has_permit(courier)))",
        "(!standing(3)&&(has_key(gate) or has_permit(courier)||has_key(door)))",
    );
    let document = Document::new(source.clone())?;
    let mut rules = document.reply_rules("rthh7ab")?;
    assert_eq!(rules.source()?, source);
    let Some(RuleExpression::Group(group)) = &mut rules.condition else {
        return Err("outer group".into());
    };
    let RuleExpression::All(items) = group.as_mut() else {
        return Err("conjunction".into());
    };
    let RuleExpression::Not(negated) = &mut items[0] else {
        return Err("negation".into());
    };
    let RuleExpression::Call { arguments, .. } = negated.as_mut() else {
        return Err("condition call".into());
    };
    arguments[0].value = "5".into();
    assert_eq!(
        rules.validate(&document)?,
        source.replace("standing(3)", "standing(5)")
    );
    Ok(())
}

#[test]
fn structural_rule_edits_keep_operators_from_retained_source() -> TestResult {
    use recite_writer_model::ConditionPath;

    let source = SOURCE.replace(
        "(standing(3) and (has_key(gate) or has_permit(courier)))",
        "(standing(3)&&has_key(gate) and has_permit(courier))",
    );
    let document = Document::new(source.clone())?;
    let mut rules = document.reply_rules("rthh7ab")?;
    let root = ConditionPath::ROOT.child(0);
    rules.condition = rules
        .condition
        .take()
        .and_then(|condition| condition.remove_at(&root.clone().child(2)));
    assert_eq!(
        rules.validate(&document)?,
        source.replace(" and has_permit(courier)", "")
    );

    let Some(RuleExpression::Call { arguments, .. }) = rules
        .condition
        .as_mut()
        .and_then(|tree| tree.at_mut(&root.clone().child(0)))
    else {
        return Err("first call".into());
    };
    arguments[0].value = "4".into();
    assert_eq!(
        rules.validate(&document)?,
        source
            .replace("standing(3)", "standing(4)")
            .replace(" and has_permit(courier)", "")
    );

    let mut rules = document.reply_rules("rthh7ab")?;
    let Some(RuleExpression::All(items)) = rules
        .condition
        .as_mut()
        .and_then(|condition| condition.at_mut(&root))
    else {
        return Err("conjunction".into());
    };
    items.push(RuleExpression::Call {
        function: "ready".into(),
        arguments: vec![],
    });
    assert_eq!(
        rules.validate(&document)?,
        source.replace("has_permit(courier))", "has_permit(courier) and ready())")
    );
    Ok(())
}

#[test]
fn negating_a_nested_call_preserves_the_surrounding_operators() -> TestResult {
    use recite_writer_model::ConditionPath;
    let source = SOURCE.replace(
        "(standing(3) and (has_key(gate) or has_permit(courier)))",
        "(!standing(3)&&(has_key(gate)||has_permit(courier)))",
    );
    let document = Document::new(source.clone())?;
    let mut rules = document.reply_rules("rthh7ab")?;
    let call = rules
        .condition
        .as_mut()
        .and_then(|tree| tree.at_mut(&ConditionPath::ROOT.child(0).child(1).child(0).child(0)))
        .ok_or("nested call")?;
    *call = RuleExpression::Not(Box::new(call.clone()));
    assert_eq!(
        rules.validate(&document)?,
        source.replace("has_key(gate)", "not (has_key(gate))")
    );
    Ok(())
}
