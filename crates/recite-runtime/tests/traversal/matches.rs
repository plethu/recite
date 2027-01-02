use super::*;

#[test]
fn match_enters_first_matching_variant_and_skips_later_arms() {
    let asset = compile_asset(
        "dialogue/start.recite",
        concat!(
            ":: start default\n",
            ":match thread_stage(thread)\n",
            "  :case tired\n",
            "    > @zysgggz\n",
            "      Tired.\n",
            "  :case _\n",
            "    > @yza4c1y\n",
            "      Fallback.\n",
            "> @pzhds6c\n",
            "  After.\n",
            "-> END\n",
        ),
    );
    let context = RecordingContext::default().with_enum("thread_stage", "tired");
    let mut session = start_scene(&asset, None).expect("starts");

    assert_line(
        next_with_context(&asset, &mut session, &context),
        "zysgggz",
        "Tired.",
    );
    assert_line(
        next_with_context(&asset, &mut session, &context),
        "pzhds6c",
        "After.",
    );
    assert_eq!(
        context.calls(),
        [RecordedCall {
            function: "thread_stage".to_owned(),
            arguments: vec![RecordedArgument::Identifier("thread".to_owned())],
        }]
    );
}

#[test]
fn match_wildcard_runs_only_when_no_variant_matches() {
    let asset = compile_asset(
        "dialogue/start.recite",
        concat!(
            ":: start default\n",
            ":match thread_stage(thread)\n",
            "  :case tired\n",
            "    > @pare4xc\n",
            "      Tired.\n",
            "  :case _\n",
            "    > @ghpb4fv\n",
            "      Fallback.\n",
            "> @hrz66vn\n",
            "  After.\n",
            "-> END\n",
        ),
    );
    let context = RecordingContext::default().with_enum("thread_stage", "rested");
    let mut session = start_scene(&asset, None).expect("starts");

    assert_line(
        next_with_context(&asset, &mut session, &context),
        "ghpb4fv",
        "Fallback.",
    );
    assert_line(
        next_with_context(&asset, &mut session, &context),
        "hrz66vn",
        "After.",
    );
}

#[test]
fn match_reports_a_variant_no_arm_handles_as_a_condition_error() {
    let asset = compile_asset(
        "dialogue/start.recite",
        concat!(
            ":: start default\n",
            ":match relationship(operator, lacuna)\n",
            "  :case cold\n",
            "    > @k3wq7ma\n",
            "      Cold.\n",
            "  :case trusted\n",
            "    > @t8vnd2c\n",
            "      Trusted.\n",
            "-> END\n",
        ),
    );
    let context = RecordingContext::default().with_enum("relationship", "1");
    let mut session = start_scene(&asset, None).expect("starts");
    let before = session.clone();

    let error = next_with_context(&asset, &mut session, &context).expect_err("unhandled variant");

    assert_eq!(
        error,
        DialogueError::UnhandledConditionEnumVariant {
            function: "relationship".to_owned(),
            variant: "1".to_owned(),
            handled: vec!["cold".to_owned(), "trusted".to_owned()],
        }
    );
    assert_eq!(
        error.to_string(),
        "condition `relationship` returned enum variant `1`, which no `:case` arm handles; \
         expected one of cold, trusted"
    );
    assert_eq!(session, before);
}

#[test]
fn match_arm_bodies_traverse_runtime_constructs() {
    let asset = compile_asset(
        "dialogue/start.recite",
        concat!(
            ":: start default\n",
            ":match stage()\n",
            "  :case tired\n",
            "    :match mood()\n",
            "      :case tired\n",
            "        > @low_line\n",
            "          Low.\n",
            "      :case _\n",
            "        > @other_line\n",
            "          Other.\n",
            "  :case _\n",
            "    > @sac29ea\n",
            "      Fallback.\n",
            "-> END\n",
        ),
    );
    let context = RecordingContext::default()
        .with_enum("stage", "tired")
        .with_enum("mood", "tired");
    let mut session = start_scene(&asset, None).expect("starts");

    assert_line(
        next_with_context(&asset, &mut session, &context),
        "low_line",
        "Low.",
    );
}

#[test]
fn match_arm_can_present_choice_and_divert() {
    let asset = compile_asset(
        "dialogue/start.recite",
        concat!(
            ":: start default\n",
            ":match stage()\n",
            "  :case tired\n",
            "    > @prompt_line\n",
            "      Pick.\n",
            "      ? @continue\n",
            "        Continue.\n",
            "        -> done\n",
            "  :case _\n",
            "    > @ks6p7br\n",
            "      Fallback.\n",
            ":: done\n",
            "> @done_line\n",
            "  Done.\n",
            "-> END\n",
        ),
    );
    let context = RecordingContext::default().with_enum("stage", "tired");
    let mut session = start_scene(&asset, None).expect("starts");

    assert!(matches!(
        next_with_context(&asset, &mut session, &context),
        Ok(DialogueEvent::Prompt { .. })
    ));
    assert_line(
        choose_with_context(
            &asset,
            &mut session,
            ChoiceId::new("continue").expect("valid choice id"),
            &context,
        ),
        "done_line",
        "Done.",
    );
}

#[test]
fn match_arm_can_emit_immediate_effect() {
    let asset = compile_asset(
        "dialogue/start.recite",
        concat!(
            ":: start default\n",
            ":match stage()\n",
            "  :case tired\n",
            "    ! immediate notify(tired)\n",
            "  :case _\n",
            "    > @c2w9t8v\n",
            "      Fallback.\n",
            "-> END\n",
        ),
    );
    let context = RecordingContext::default().with_enum("stage", "tired");
    let mut session = start_scene(&asset, None).expect("starts");

    let event = next_with_context(&asset, &mut session, &context).expect("effect succeeds");
    let DialogueEvent::Effect(effect) = event else {
        panic!("expected effect event");
    };
    assert_eq!(effect.function, "notify");
    assert_eq!(effect.mode, EffectMode::Immediate);
}

#[test]
fn match_arm_can_enter_nested_if() {
    let asset = compile_asset(
        "dialogue/start.recite",
        concat!(
            ":: start default\n",
            ":match stage()\n",
            "  :case tired\n",
            "    :if trusts(player)\n",
            "      > @trusted_line\n",
            "        Trusted.\n",
            "  :case _\n",
            "    > @ck2sypk\n",
            "      Fallback.\n",
            "-> END\n",
        ),
    );
    let context = RecordingContext::default()
        .with_enum("stage", "tired")
        .with("trusts", true);
    let mut session = start_scene(&asset, None).expect("starts");

    assert_line(
        next_with_context(&asset, &mut session, &context),
        "trusted_line",
        "Trusted.",
    );
}

#[test]
fn match_condition_failure_keeps_session_position() {
    let asset = compile_asset(
        "dialogue/start.recite",
        concat!(
            ":: start default\n",
            ":match mood()\n",
            "  :case tired\n",
            "    > @x5zsw2g\n",
            "      Tired.\n",
            "  :case _\n",
            "    > @bk8hkap\n",
            "      Fallback.\n",
            "-> END\n",
        ),
    );
    let failing = RecordingContext::default().failing("mood", "mood service unavailable");
    let passing = RecordingContext::default().with_enum("mood", "tired");
    let mut session = start_scene(&asset, None).expect("starts");

    assert_eq!(
        next_with_context(&asset, &mut session, &failing),
        Err(DialogueError::ConditionEvaluationFailed {
            function: "mood".to_owned(),
            reason: "mood service unavailable".to_owned(),
            kind: recite_runtime::ConditionEvaluationErrorKind::EvaluationFailed,
        })
    );
    assert_line(
        next_with_context(&asset, &mut session, &passing),
        "x5zsw2g",
        "Tired.",
    );
}

#[test]
fn match_reports_wrong_condition_kind() {
    let asset = compile_asset(
        "dialogue/start.recite",
        concat!(
            ":: start default\n",
            ":match mood()\n",
            "  :case tired\n",
            "    > @mejve7j\n",
            "      Tired.\n",
            "  :case _\n",
            "    > @ny32zmj\n",
            "      Fallback.\n",
            "-> END\n",
        ),
    );
    let context = RecordingContext::default().with("mood", true);
    let mut session = start_scene(&asset, None).expect("starts");

    assert_eq!(
        next_with_context(&asset, &mut session, &context),
        Err(DialogueError::ConditionResultTypeMismatch {
            function: "mood".to_owned(),
            expected: ConditionExpectedType::Enum,
            actual: ConditionExpectedType::Bool,
        })
    );
}

#[test]
fn boolean_condition_reports_wrong_condition_kind() {
    let asset = compile_asset(
        "dialogue/start.recite",
        concat!(
            ":: start default\n",
            ":if mood()\n",
            "  > @secret\n",
            "    Secret.\n",
            "-> END\n",
        ),
    );
    let context = RecordingContext::default().with_enum("mood", "tired");
    let mut session = start_scene(&asset, None).expect("starts");

    assert_eq!(
        next_with_context(&asset, &mut session, &context),
        Err(DialogueError::ConditionResultTypeMismatch {
            function: "mood".to_owned(),
            expected: ConditionExpectedType::Bool,
            actual: ConditionExpectedType::Enum,
        })
    );
}

#[test]
fn nested_match_selects_its_own_arms_at_every_level() {
    let asset = compile_asset(
        "dialogue/start.recite",
        concat!(
            ":: start default\n",
            ":match outer_stage(thread)\n",
            "  :case tired\n",
            "    :match inner_stage(thread)\n",
            "      :case tired\n",
            "        > @nm7aa1x\n",
            "          Both tired.\n",
            "      :case _\n",
            "        > @nm7aa2x\n",
            "          Outer tired only.\n",
            "  :case _\n",
            "    > @nm7aa3x\n",
            "      Outer other.\n",
            "-> END\n",
        ),
    );
    for (outer, inner, expected) in [
        ("tired", "tired", "nm7aa1x"),
        ("tired", "rested", "nm7aa2x"),
        ("rested", "tired", "nm7aa3x"),
        ("rested", "rested", "nm7aa3x"),
    ] {
        let context = RecordingContext::default()
            .with_enum("outer_stage", outer)
            .with_enum("inner_stage", inner);
        let mut session = start_scene(&asset, None).expect("starts");
        let DialogueEvent::Line(line) =
            next_with_context(&asset, &mut session, &context).expect("advances")
        else {
            panic!("expected a line for {outer}/{inner}");
        };
        assert_eq!(line.id.as_str(), expected, "{outer}/{inner}");
    }
}

#[test]
fn a_variant_arm_after_the_wildcard_in_an_older_asset_is_still_selected() {
    // Validation now requires the wildcard to be last; an asset compiled
    // before that keeps selecting a variant's own arm wherever it sits.
    let mut asset = compile_asset(
        "dialogue/start.recite",
        concat!(
            ":: start default\n",
            ":match thread_stage(thread)\n",
            "  :case tired\n",
            "    > @wv8tir1\n",
            "      Tired.\n",
            "  :case _\n",
            "    > @wv8oth1\n",
            "      Other.\n",
            "-> END\n",
        ),
    )
    .into_payload();
    asset.match_arms.swap(0, 1);
    let asset = recite_core::compiled::CompiledDialogue::new(asset);
    for (stage, expected) in [("tired", "wv8tir1"), ("rested", "wv8oth1")] {
        let context = RecordingContext::default().with_enum("thread_stage", stage);
        let mut session = start_scene(&asset, None).expect("starts");
        let DialogueEvent::Line(line) =
            next_with_context(&asset, &mut session, &context).expect("advances")
        else {
            panic!("expected a line for {stage}");
        };
        assert_eq!(line.id.as_str(), expected, "{stage}");
    }
}

/// Evaluates every condition to its first named variant, keeping what each query offered.
#[derive(Default)]
struct OfferedVariants(RefCell<Vec<(Vec<String>, bool)>>);

impl recite_runtime::DialogueContext for OfferedVariants {
    fn evaluate_condition(
        &self,
        query: ConditionQuery<'_>,
    ) -> Result<recite_runtime::ConditionValue, ConditionEvaluationError> {
        let variants: Vec<String> = query.enum_variants().map(str::to_owned).collect();
        self.0
            .borrow_mut()
            .push((variants.clone(), query.accepts_other_variants()));
        Ok(match query.expected_type() {
            ConditionExpectedType::Bool => recite_runtime::ConditionValue::Bool(true),
            ConditionExpectedType::Enum => {
                recite_runtime::ConditionValue::EnumVariant(variants[0].clone())
            }
        })
    }
}

#[test]
fn condition_queries_offer_the_match_variants_only_to_enum_conditions() {
    let asset = compile_asset(
        "dialogue/start.recite",
        concat!(
            ":: start default\n",
            ":if ready()\n",
            "  > @c3vt8kq\n",
            "    Ready.\n",
            ":match thread_stage(thread)\n",
            "  :case tired\n",
            "    > @w6rm2hd\n",
            "      Tired.\n",
            "  :case rested\n",
            "    > @f9pz4ne\n",
            "      Rested.\n",
            "  :case _\n",
            "    > @j2kd7tx\n",
            "      Other.\n",
            "-> END\n",
        ),
    );
    let bytes = recite_core::compiled::encode_compiled_dialogue(&asset).unwrap();
    let flat = recite_core::compiled::FlatDialogue::read(&bytes).unwrap();
    let context = OfferedVariants::default();
    let mut owned = start_scene(&asset, None).unwrap();
    let borrowed = RefCell::new(start_scene(&flat, None).unwrap());
    for line in ["c3vt8kq", "w6rm2hd"] {
        let compared = RefCell::new(None);
        let owned_event = runtime_next(&asset, &mut owned, &|expected: ConditionQuery<'_>| {
            let result = runtime_next(
                &flat,
                &mut borrowed.borrow_mut(),
                &|actual: ConditionQuery<'_>| {
                    assert_eq!(expected, actual);
                    let debug = format!("{actual:?}");
                    assert!(!debug.contains("Rested."));
                    assert_eq!(debug, format!("{expected:?}"));
                    assert_eq!(
                        format!("{:?}", actual.arguments()),
                        format!("{:?}", expected.arguments())
                    );
                    if actual.expected_type() == ConditionExpectedType::Enum {
                        assert!(debug.contains("rested"));
                        assert!(debug.contains("thread"));
                    }
                    recite_runtime::DialogueContext::evaluate_condition(&context, actual)
                },
            )
            .unwrap();
            compared.replace(Some(result));
            recite_runtime::DialogueContext::evaluate_condition(&context, expected)
        })
        .unwrap();
        assert_eq!(compared.into_inner().as_ref(), Some(&owned_event));
        assert!(matches!(owned_event, DialogueEvent::Line(event) if event.id.as_str() == line));
    }
    assert_eq!(
        context.0.take(),
        [
            (Vec::new(), false),
            (Vec::new(), false),
            (vec!["tired".to_owned(), "rested".to_owned()], true),
            (vec!["tired".to_owned(), "rested".to_owned()], true),
        ]
    );
}

#[path = "matches/shared_empty.rs"]
mod shared_empty;
