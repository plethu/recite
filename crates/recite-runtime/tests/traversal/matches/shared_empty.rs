use super::*;

#[test]
fn flat_traversal_accepts_shared_empty_match_arms() {
    use recite_core::compiled::{
        DialogueRef, FlatDialogue, StatementIndex, StatementRange, encode_compiled_dialogue,
    };

    let asset = compile_asset(
        "dialogue/shared.recite",
        concat!(
            ":: start default\n",
            ":match thread_stage(thread)\n",
            "  :case _\n",
            "    > @first\n",
            "      First.\n",
            ":match thread_stage(thread)\n",
            "  :case _\n",
            "    > @second\n",
            "      Second.\n",
            "> @after\n",
            "  After.\n",
            "-> END\n",
        ),
    );
    let mut payload = asset.into_payload();
    let shared = MatchArmRange::new(MatchArmIndex::new(0), 1);
    for statement in &mut payload.statements {
        if let CompiledStatementKind::Match { arms, .. } = &mut statement.kind {
            *arms = shared;
        }
    }
    payload.match_arms[0].statements = StatementRange::new(StatementIndex::new(0), 0);
    let owned = CompiledDialogue::new(payload);
    let bytes = encode_compiled_dialogue(&owned).unwrap();
    let flat = FlatDialogue::read(&bytes).unwrap();

    for asset in [DialogueRef::from(&owned), (&flat).into()] {
        let context = |query: ConditionQuery<'_>| {
            assert_eq!(query.expected_type(), ConditionExpectedType::Enum);
            assert_eq!(
                query.arguments().iter().collect::<Vec<_>>(),
                [ConditionArgument::Identifier("thread")]
            );
            assert!(query.accepts_other_variants());
            assert_eq!(query.enum_variants().count(), 0);
            Ok(recite_runtime::ConditionValue::EnumVariant(
                "rested".to_owned(),
            ))
        };
        let mut session = start_scene(asset, None).unwrap();
        assert_line(
            runtime_next(asset, &mut session, &context),
            "after",
            "After.",
        );
    }
}
