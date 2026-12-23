use super::*;

#[test]
fn long_utf8_values_use_direct_nonempty_windows_without_loss_or_unbounded_output() {
    for text in [
        String::new(),
        format!("{}🚉", "x".repeat(999)),
        "駅🚉".repeat(30_000),
    ] {
        let field = Field::text("String argument", text.as_str());
        let parts = field.part(PageIndex::FIRST).parts;
        let mut restored = String::new();
        for index in 0..parts {
            let part = field.part(PageIndex::new(index));
            assert!(part.value.len() <= 1_003);
            assert!(text.is_empty() || !part.value.is_empty());
            restored.push_str(&part.value);
        }
        assert_eq!(restored, text);
        assert_eq!(
            field.part(PageIndex::new(usize::MAX)).part,
            PageIndex::new(parts - 1)
        );
    }
}

#[test]
fn large_condition_and_nested_runtime_error_reasons_stay_borrowed_and_paged() {
    use recite_runtime::{DialogueError, preview::PreviewError};
    use recite_writer_model::Workbench;
    let mut model =
        Workbench::new(":: start default\n:if accepts()\n  > @ffee6p8\n    Accepted.\n-> END\n")
            .unwrap();
    model.start_preview().unwrap();
    let request_id = model
        .preview_page()
        .unwrap()
        .condition
        .as_ref()
        .unwrap()
        .id();
    let reason = "駅🚉".repeat(100_000);
    for error in [
        PreviewError::ConditionFailed {
            request_id,
            reason: reason.clone(),
        },
        PreviewError::Runtime(DialogueError::LocaleLookupFailed {
            id: "ffee6p8".into(),
            reason: reason.clone(),
        }),
    ] {
        let fields = error::fields(&error);
        assert!(fields.len() <= 7);
        let field = fields.iter().find(|field| field.name == "Reason").unwrap();
        assert!(
            matches!(field.value, Value::Text(Cow::Borrowed(_))),
            "error text must not be copied before selecting its visible part"
        );
        let parts = field.part(PageIndex::FIRST).parts;
        for index in [0, parts / 2, parts - 1] {
            let part = field.part(PageIndex::new(index));
            assert!(!part.value.is_empty() && part.value.len() <= 1_003);
            assert!(reason.contains(&part.value));
        }
    }
}

#[test]
fn schema_fingerprint_differences_remain_inspectable_beyond_the_first_hex_page() {
    use recite_runtime::{
        preview::PreviewError,
        snapshot::{
            DialogueContentFingerprintSnapshot, DialogueSchemaFingerprintSnapshot,
            DialogueSessionSnapshotError,
        },
    };
    for length in [32, 1_000_026] {
        let mut digest = vec![0; length];
        digest[length - 1] = 255;
        let error = PreviewError::SessionSnapshot(DialogueSessionSnapshotError::SchemaMismatch {
            asset_id: "fixture".into(),
            expected_schema_fingerprint: DialogueSchemaFingerprintSnapshot::Fingerprint(
                DialogueContentFingerprintSnapshot {
                    algorithm: "sha256".into(),
                    digest: vec![0; length],
                },
            ),
            actual_schema_fingerprint: DialogueSchemaFingerprintSnapshot::Fingerprint(
                DialogueContentFingerprintSnapshot {
                    algorithm: "sha256".into(),
                    digest,
                },
            ),
        });
        let fields = error::fields(&error);
        assert_eq!(fields.len(), 6);
        let expected = fields
            .iter()
            .find(|field| field.name == "Expected schema digest")
            .unwrap();
        let actual = fields
            .iter()
            .find(|field| field.name == "Actual schema digest")
            .unwrap();
        assert!(matches!(actual.value, Value::Hex(bytes) if bytes.len() == length));
        let (excerpt, truncated) = actual.excerpt();
        assert!(excerpt.len() <= 160);
        assert_eq!(truncated, length > 80);
        let last = actual.part(PageIndex::new(usize::MAX));
        assert!(last.value.len() <= 1_000);
        assert!(last.value.ends_with("ff"));
        assert!(
            expected
                .part(PageIndex::new(usize::MAX))
                .value
                .ends_with("00")
        );
        if length > 500 {
            assert_eq!(
                expected.part(PageIndex::FIRST).value,
                actual.part(PageIndex::FIRST).value
            );
            assert_ne!(last.part, PageIndex::FIRST);
        }
    }
    let error = PreviewError::SessionSnapshot(DialogueSessionSnapshotError::SchemaMismatch {
        asset_id: "fixture".into(),
        expected_schema_fingerprint: DialogueSchemaFingerprintSnapshot::NoSchema,
        actual_schema_fingerprint: DialogueSchemaFingerprintSnapshot::NoSchema,
    });
    let fields = error::fields(&error);
    assert_eq!(fields.len(), 4);
    assert_eq!(fields[2].part(PageIndex::FIRST).value, "No schema");
}

#[test]
fn preview_level_errors_name_their_category_and_keep_reasons_borrowed() {
    use recite_runtime::preview::PreviewError;
    fn text<'a>(field: &'a Field<'_>) -> &'a str {
        match &field.value {
            Value::Text(text) => text,
            Value::Hex(_) => panic!("{} should be text", field.name),
        }
    }
    let reason = "missing asset hash";
    // Each variant with the detail it must show; supplied reasons stay borrowed.
    let cases = [
        (
            PreviewError::AssetRevisionFailed {
                reason: reason.into(),
            },
            Some(reason),
        ),
        (PreviewError::ConditionPending, None),
        (PreviewError::ConditionNotPending, None),
        (
            PreviewError::ConditionReplayMismatch {
                mismatch: reason.into(),
            },
            Some(reason),
        ),
        (PreviewError::ConditionRequestIdOverflow, None),
        (PreviewError::SnapshotPendingCondition, None),
        (
            PreviewError::SnapshotEncodeFailed {
                reason: reason.into(),
            },
            Some(reason),
        ),
        (
            PreviewError::SnapshotDecodeFailed {
                reason: reason.into(),
            },
            Some(reason),
        ),
        (PreviewError::SnapshotStateMismatch, None),
    ];
    let mut categories = std::collections::BTreeSet::new();
    for (error, supplied) in &cases {
        let fields = error::fields(error);
        assert_eq!(fields.len(), 2);
        assert_eq!(fields[0].name, "Error");
        assert!(
            categories.insert(text(&fields[0]).to_owned()),
            "duplicate category"
        );
        assert_eq!(fields[1].name, "Reason");
        assert_ne!(text(&fields[1]), "");
        if let Some(supplied) = supplied {
            assert!(matches!(fields[1].value, Value::Text(Cow::Borrowed(_))));
            assert_eq!(text(&fields[1]), *supplied);
        }
    }
    let format = error::fields(&PreviewError::UnsupportedSnapshotFormat {
        snapshot_format_version: 9,
    });
    assert_eq!(text(&format[0]), "Unsupported snapshot format");
    assert_eq!(
        (format[1].name.as_ref(), text(&format[1])),
        ("Format version", "9")
    );
}

#[test]
fn runtime_errors_name_their_category_and_the_values_a_writer_needs() {
    use recite_core::{ChoiceId, EffectId};
    use recite_runtime::{
        AssetContentDifference, ConditionEvaluationErrorKind, ConditionExpectedType, DialogueError,
        preview::PreviewError,
    };
    let effect = |id: &str| EffectId::new(id).expect("effect ID");
    let choice = |id: &str| ChoiceId::new(id).expect("choice ID");
    let source_map = AssetContentDifference::SourceMap.to_string();
    let (enum_type, bool_type) = (
        ConditionExpectedType::Enum.to_string(),
        ConditionExpectedType::Bool.to_string(),
    );
    let cases = [
        (
            DialogueError::UnknownBlock {
                block: "cellar".into(),
            },
            vec![("Error", "Unknown beat"), ("Beat", "cellar")],
        ),
        (
            DialogueError::UnsupportedCompiledFormat {
                format_version: 9,
                compiler_compatibility_version: 4,
            },
            vec![
                ("Error", "Unsupported compiled format"),
                ("Format version", "9"),
                ("Compiler compatibility version", "4"),
            ],
        ),
        (
            DialogueError::AssetMismatch {
                expected_asset_id: "inn".into(),
                actual_asset_id: "dock".into(),
                expected_format_version: 1,
                actual_format_version: 2,
                expected_compiler_compatibility_version: 3,
                actual_compiler_compatibility_version: 4,
            },
            vec![
                ("Error", "Asset mismatch"),
                ("Expected asset", "inn"),
                ("Actual asset", "dock"),
                ("Expected format version", "1"),
                ("Actual format version", "2"),
                ("Expected compiler compatibility", "3"),
                ("Actual compiler compatibility", "4"),
            ],
        ),
        (
            DialogueError::AssetContentMismatch {
                asset_id: "inn".into(),
                difference: AssetContentDifference::SourceMap,
            },
            vec![
                ("Error", "Asset content mismatch"),
                ("Asset", "inn"),
                ("Reason", &source_map),
            ],
        ),
        (
            DialogueError::MalformedCompiledAsset {
                reason: "truncated".into(),
            },
            vec![
                ("Error", "Malformed compiled asset"),
                ("Reason", "truncated"),
            ],
        ),
        (
            DialogueError::EffectPending {
                effect: effect("ring"),
            },
            vec![("Error", "Effect pending"), ("Effect ID", "ring")],
        ),
        (
            DialogueError::NoEffectPending {
                effect: effect("ring"),
            },
            vec![("Error", "No effect pending"), ("Effect ID", "ring")],
        ),
        (
            DialogueError::WrongEffectAcknowledgement {
                expected: effect("ring"),
                actual: effect("knock"),
            },
            vec![
                ("Error", "Wrong effect acknowledgement"),
                ("Expected effect ID", "ring"),
                ("Actual effect ID", "knock"),
            ],
        ),
        (
            DialogueError::PromptPending {
                choices: vec![choice("stay"), choice("go")],
            },
            vec![("Error", "Choice pending"), ("Offered choices", "2")],
        ),
        (
            DialogueError::NoPromptPending {
                choice: choice("stay"),
            },
            vec![("Error", "No choice pending"), ("Choice ID", "stay")],
        ),
        (
            DialogueError::InvalidChoice {
                choice: choice("fly"),
                prompt_choices: vec![choice("stay")],
            },
            vec![
                ("Error", "Invalid choice"),
                ("Choice ID", "fly"),
                ("Offered choices", "1"),
            ],
        ),
        (
            DialogueError::ConditionEvaluationFailed {
                function: "has_key".into(),
                reason: "no inventory".into(),
                kind: ConditionEvaluationErrorKind::EvaluationFailed,
            },
            vec![
                ("Error", "Condition evaluation failed"),
                ("Function", "has_key"),
                ("Reason", "no inventory"),
            ],
        ),
        (
            DialogueError::ConditionResultTypeMismatch {
                function: "mood".into(),
                expected: ConditionExpectedType::Enum,
                actual: ConditionExpectedType::Bool,
            },
            vec![
                ("Error", "Condition result type mismatch"),
                ("Function", "mood"),
                ("Expected type", &enum_type),
                ("Actual type", &bool_type),
            ],
        ),
        (
            DialogueError::UnhandledConditionEnumVariant {
                function: "mood".into(),
                variant: "wistful".into(),
                handled: vec!["calm".into(), "angry".into()],
            },
            vec![
                ("Error", "Unhandled condition variant"),
                ("Function", "mood"),
                ("Variant", "wistful"),
                ("Handled variants", "calm, angry"),
            ],
        ),
        (
            DialogueError::ConditionDepthLimitExceeded { limit: 64 },
            vec![("Error", "Condition depth exceeded"), ("Depth limit", "64")],
        ),
        (
            DialogueError::InterpolationValueFailed {
                name: "coins".into(),
                reason: "not a number".into(),
            },
            vec![
                ("Error", "Interpolation failed"),
                ("Value name", "coins"),
                ("Reason", "not a number"),
            ],
        ),
        (
            DialogueError::MissingInterpolationValue {
                name: "coins".into(),
            },
            vec![
                ("Error", "Missing interpolation value"),
                ("Value name", "coins"),
            ],
        ),
        (
            DialogueError::InvalidInterpolationSyntax {
                reason: "unclosed brace".into(),
            },
            vec![
                ("Error", "Invalid interpolation syntax"),
                ("Reason", "unclosed brace"),
            ],
        ),
        (
            DialogueError::InvalidPluralCount {
                name: "coins".into(),
                reason: "negative".into(),
            },
            vec![
                ("Error", "Invalid plural count"),
                ("Value name", "coins"),
                ("Reason", "negative"),
            ],
        ),
        (
            DialogueError::SessionEnded,
            vec![
                ("Error", "Session ended"),
                ("Reason", "The conversation has already ended"),
            ],
        ),
        (
            DialogueError::TraversalLimitExceeded { limit: 10_000 },
            vec![
                ("Error", "Traversal limit exceeded"),
                ("Step limit", "10000"),
            ],
        ),
    ];
    for (runtime, expected) in cases {
        let error = PreviewError::Runtime(runtime);
        let fields: Vec<_> = error::fields(&error)
            .iter()
            .map(|field| (field.name.to_string(), field.part(PageIndex::FIRST).value))
            .collect();
        let expected: Vec<_> = expected
            .into_iter()
            .map(|(name, value)| (name.to_owned(), value.to_owned()))
            .collect();
        assert_eq!(fields, expected);
    }
}
