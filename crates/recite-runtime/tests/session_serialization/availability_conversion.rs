use super::*;

fn pending_prompt_snapshot_for_conversion_test() -> (
    recite_core::compiled::CompiledDialogue,
    DialogueSessionSnapshot,
) {
    let asset = compile_asset(
        "dialogue/start.recite",
        concat!(
            ":: start default\n",
            "> @edg92mr\n",
            "  What next?\n",
            "  ? @e4ms8dx\n",
            "    Work.\n",
            "    -> END\n",
        ),
    );
    let mut session = start_scene(&asset, None).expect("starts");
    next(&asset, &mut session).expect("emits prompt");
    let snapshot = snapshot_session(&asset, &session).expect("session snapshots");
    (asset, snapshot)
}

fn reason_snapshot(id: &str) -> DialogueChoiceAvailabilityReasonSnapshot {
    DialogueChoiceAvailabilityReasonSnapshot {
        id: id.to_owned(),
        source_text: "requires=(trust_gte(hazel, rhea, 3))".to_owned(),
        text: "hazel does not trust rhea enough (3).".to_owned(),
        origin: None,
        args: Vec::new(),
    }
}

#[test]
fn malformed_primary_reason_id_preserves_typed_conversion_source() {
    let (asset, mut snapshot) = pending_prompt_snapshot_for_conversion_test();
    snapshot
        .pending_prompt
        .as_mut()
        .expect("pending prompt")
        .choices[0]
        .availability =
        DialogueChoiceAvailabilitySnapshot::unavailable(Some(reason_snapshot("")), None);

    let error = restore_session(&asset, &snapshot).expect_err("empty reason ID is invalid");
    let DialogueSessionSnapshotError::Invalid {
        reason,
        source: Some(source),
    } = &error
    else {
        panic!("expected typed invalid-session-snapshot source, got {error:?}");
    };
    assert_eq!(reason, &source.to_string());
    assert!(matches!(
        source.as_ref(),
        DialogueSessionSnapshotConversionError::InvalidAvailabilityReasonId {
            id,
            source: recite_core::CoreValueError::EmptyId {
                kind: "AvailabilityReasonId"
            },
        } if id.is_empty()
    ));
    assert!(std::error::Error::source(&error).is_some());
}

#[test]
fn malformed_nested_reason_id_preserves_typed_conversion_source() {
    let (asset, mut snapshot) = pending_prompt_snapshot_for_conversion_test();
    snapshot
        .pending_prompt
        .as_mut()
        .expect("pending prompt")
        .choices[0]
        .availability = DialogueChoiceAvailabilitySnapshot::unavailable(
        None,
        Some(DialogueChoiceAvailabilityReasonTreeSnapshot::All(vec![
            DialogueChoiceAvailabilityReasonTreeSnapshot::Reason(reason_snapshot("  ")),
        ])),
    );

    let error = restore_session(&asset, &snapshot).expect_err("blank reason ID is invalid");
    let DialogueSessionSnapshotError::Invalid {
        reason,
        source: Some(source),
    } = &error
    else {
        panic!("expected typed invalid-session-snapshot source, got {error:?}");
    };
    assert_eq!(reason, &source.to_string());
    assert!(matches!(
        source.as_ref(),
        DialogueSessionSnapshotConversionError::InvalidAvailabilityReasonId {
            id,
            source: recite_core::CoreValueError::EmptyId {
                kind: "AvailabilityReasonId"
            },
        } if id == "  "
    ));
    assert!(std::error::Error::source(&error).is_some());
}

#[test]
fn available_choice_with_reason_data_is_rejected_when_decoded() {
    let (_, snapshot) = pending_prompt_snapshot_for_conversion_test();
    let encoded = serde_json::to_value(&snapshot).expect("snapshot encodes");
    assert_eq!(
        encoded["pending_prompt"]["choices"][0]["availability"],
        serde_json::json!({
            "is_available": true,
            "primary_reason": null,
            "reason_tree": null,
        }),
        "availability keeps its flat saved record"
    );
    for (field, value) in [
        (
            "primary_reason",
            serde_json::to_value(reason_snapshot("requirement")).expect("reason encodes"),
        ),
        (
            "reason_tree",
            serde_json::json!({ "requirement_source_text": "forged requirement" }),
        ),
    ] {
        let mut forged = encoded.clone();
        forged["pending_prompt"]["choices"][0]["availability"][field] = value;
        let error = serde_json::from_value::<DialogueSessionSnapshot>(forged)
            .expect_err("contradictory availability is invalid");
        assert!(
            error
                .to_string()
                .contains("an available choice cannot carry unavailability reasons"),
            "{field}: {error}"
        );
    }
}
