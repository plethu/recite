use std::fs;
use std::io;
use std::path::PathBuf;

use bevy_app::App;
use bevy_asset::{AssetPlugin, Assets};
use bevy_ecs::message::{MessageCursor, Messages};
use recite_adapter::resume_names::{fallback_reason_name, resume_level_name};
use recite_bevy::{
    AdapterErrorKind, ReciteCatalog, ReciteConditions, ReciteDialogueAsset, ReciteInterpolation,
    ReciteOutput, ReciteOutputValue, ReciteOwner, RecitePlugin, ReciteRequest, ReciteRestore,
    ReciteStart,
};
use recite_compiler::compile::{CompileInput, CompileOptions, compile_inputs};
use recite_core::{
    ChoiceId, EffectId, LocaleId, ScalarValue,
    compiled::{
        CompiledAssetId, CompilerVersion, ContentFingerprint, SchemaFingerprint, SourceMapId,
    },
};
use recite_runtime::resume::ResumeOptions;
use recite_runtime::{
    ConditionEvaluationError, ConditionValue, DialogueEvent, DialoguePluralResolutionOutcome,
    EffectAck,
    localisation::{LocaleMatch, PluralResolutionOutcome},
};
use serde_json::Value;

#[path = "conformance/support.rs"]
mod support;
use support::*;

fn locale_id(value: &str) -> LocaleId {
    LocaleId::new(value).unwrap_or_else(|error| panic!("locale: {error}"))
}

#[test]
fn plural_line_structured_metadata_adapter_runner_required() -> TestResult<()> {
    let case = scenario("plural_line_structured_metadata_adapter_runner_required")?;
    assert_eq!(case["execution_mode"], "adapter_runner_required");
    let fixture = case["steps"][0]["operation"]["fixture"]
        .as_str()
        .expect("fixture");
    let expected = &case["steps"][2]["expect"]["line_plural"];
    let mut app = App::new();
    app.add_plugins((AssetPlugin::default(), RecitePlugin));
    app.world_mut()
        .resource_mut::<ReciteInterpolation>()
        .0
        .insert("count".to_owned(), ScalarValue::Integer(2));
    app.world_mut()
        .resource_mut::<ReciteCatalog>()
        .0
        .set_plural_forms(&locale_id("fr-FR"), "nplurals=2; plural=(n != 1);")
        .expect("plural rule");
    app.world_mut()
        .resource_mut::<ReciteCatalog>()
        .0
        .insert_plural(
            &locale_id("fr-FR"),
            "plural_line",
            "You have one letter.",
            "You have {count} letters.",
            vec![
                "Vous avez une lettre.".to_owned(),
                "Vous avez {count} lettres.".to_owned(),
            ],
            None,
        )
        .expect("plural entry");
    let handle = app
        .world_mut()
        .resource_mut::<Assets<ReciteDialogueAsset>>()
        .add(fixture_asset(fixture)?);
    app.update();
    let mut start = ReciteStart::new(handle);
    start.locale = Some(locale_id("fr-FR"));
    app.world_mut()
        .resource_mut::<Messages<ReciteRequest>>()
        .write(ReciteRequest::Start(start));
    app.update();
    let mut cursor = MessageCursor::<ReciteOutput>::default();
    let output = cursor
        .read(app.world().resource::<Messages<ReciteOutput>>())
        .last()
        .expect("output");
    let ReciteOutputValue::Dialogue(events) = &output.value else {
        panic!("dialogue batch");
    };
    let Some(DialogueEvent::Line(line)) = events.first() else {
        panic!("plural line");
    };
    let plural = line.plural.as_ref().expect("structured plural metadata");
    assert_eq!(
        plural.singular_source_text,
        expected["singular_source_text"]
    );
    assert_eq!(plural.plural_source_text, expected["plural_source_text"]);
    assert_eq!(plural.count, expected["count"].as_i64().expect("count"));
    assert_eq!(
        plural.selected_arm,
        usize::try_from(expected["selected_arm"].as_u64().expect("arm")).expect("in range")
    );
    let resolution = &expected["resolution"];
    assert_eq!(
        resolution["matched_arm"]
            .as_u64()
            .map(|arm| usize::try_from(arm).expect("in range")),
        Some(plural.selected_arm)
    );
    assert_eq!(
        plural.resolution.outcome,
        DialoguePluralResolutionOutcome::Translated {
            matched: Some(LocaleMatch::new(
                locale_id(
                    resolution["matched_locale"]
                        .as_str()
                        .expect("matched locale")
                ),
                resolution["matched_context"]
                    .as_str()
                    .expect("matched context"),
                resolution["matched_key"].as_str().expect("matched key"),
            )),
        }
    );
    assert_eq!(
        plural.resolution.attempts.len(),
        expected["resolution"]["attempts"]
            .as_array()
            .expect("attempts")
            .len()
    );
    for (actual, expected) in plural.resolution.attempts.iter().zip(
        expected["resolution"]["attempts"]
            .as_array()
            .expect("attempts"),
    ) {
        assert_eq!(actual.locale.as_str(), expected["locale"]);
        assert_eq!(actual.context, expected["context"]);
        assert_eq!(actual.key, expected["key"]);
        assert_eq!(
            actual.selected_arm,
            expected["selected_arm"]
                .as_u64()
                .map(|arm| usize::try_from(arm).expect("in range"))
        );
        assert_eq!(
            actual.outcome,
            match expected["outcome"].as_str().expect("outcome") {
                "matched" => PluralResolutionOutcome::Matched,
                "missing_entry" => PluralResolutionOutcome::MissingEntry,
                "missing_translation" => PluralResolutionOutcome::MissingTranslation,
                "missing_plural_forms" => PluralResolutionOutcome::MissingPluralForms,
                other => panic!("unknown expected outcome {other}"),
            }
        );
    }
    assert_eq!(line.text, "Vous avez 2 lettres.");
    Ok(())
}

#[test]
fn localisation_error_adapter_runner_required() -> TestResult<()> {
    let case = scenario("localisation_error_adapter_runner_required")?;
    assert_eq!(case["execution_mode"], "adapter_runner_required");
    let fixture = case["steps"][0]["operation"]["fixture"]
        .as_str()
        .expect("fixture");
    let _asset = fixture_asset(fixture)?;
    let mut app = App::new();
    app.add_plugins((AssetPlugin::default(), RecitePlugin));
    let error = app
        .world_mut()
        .resource_mut::<ReciteCatalog>()
        .0
        .set_plural_forms(&locale_id("fr-FR"), "nplurals=2; plural=(n == 42 ? 2 : 0);")
        .expect_err("malformed catalog must fail at import");
    assert_eq!(error.kind(), AdapterErrorKind::Localisation);
    assert_eq!(error.code(), case["steps"][1]["expect"]["error_category"]);
    Ok(())
}

#[test]
fn lifecycle_and_choice_error_cases_use_published_categories() -> TestResult<()> {
    let (mut app, handle) = app_with_surface()?;
    register_trusts(&mut app, false);
    let mut cursor = MessageCursor::<ReciteOutput>::default();
    let opening = send(&mut app, &mut cursor, start(handle.clone(), None))?;
    assert!(matches!(opening.value, ReciteOutputValue::Dialogue(_)));
    assert_case_error(
        send(&mut app, &mut cursor, start(handle.clone(), None))?,
        "session_already_active_error_second_start",
    )?;
    assert_case_error(
        send(
            &mut app,
            &mut cursor,
            ReciteRequest::SelectChoice(
                ChoiceId::new("missing_choice").expect("syntactically valid missing ID"),
            ),
        )?,
        "invalid_choice_error_unknown_choice_id",
    )?;
    assert_case_error(
        send(
            &mut app,
            &mut cursor,
            ReciteRequest::SelectChoice(ChoiceId::new("j12cqy0").expect("unavailable choice")),
        )?,
        "unavailable_choice_error_conditioned_choice",
    )?;
    send(&mut app, &mut cursor, ReciteRequest::End)?;
    assert_case_error(
        send(
            &mut app,
            &mut cursor,
            ReciteRequest::SelectChoice(ChoiceId::new("mkkr74x").expect("choice")),
        )?,
        "no_active_session_error_after_explicit_end",
    )?;
    assert_case_error(
        send(&mut app, &mut cursor, start(handle, Some("missing_block")))?,
        "unknown_start_block_error_missing_block",
    )?;
    Ok(())
}

#[test]
fn recheck_prompt_applies_conditions_changed_after_the_prompt_arrived() -> TestResult<()> {
    let (mut app, handle) = app_with_surface()?;
    register_trusts(&mut app, false);
    let mut cursor = MessageCursor::<ReciteOutput>::default();
    let opening = send(&mut app, &mut cursor, start(handle, None))?;
    assert_eq!(locked_route_available(&opening), Some(false));

    // The game handles the immediate effect that arrived with the prompt, and its state changes.
    register_trusts(&mut app, true);
    let rechecked = send(&mut app, &mut cursor, ReciteRequest::RecheckPrompt)?;

    assert_eq!(locked_route_available(&rechecked), Some(true));
    let chosen = send(
        &mut app,
        &mut cursor,
        ReciteRequest::SelectChoice(ChoiceId::new("j12cqy0").expect("choice")),
    )?;
    assert!(matches!(chosen.value, ReciteOutputValue::Dialogue(_)));
    Ok(())
}

/// Whether the output's prompt offers `j12cqy0` as available.
fn locked_route_available(output: &ReciteOutput) -> Option<bool> {
    let ReciteOutputValue::Dialogue(events) = &output.value else {
        return None;
    };
    events.iter().rev().find_map(|event| match event {
        DialogueEvent::Prompt { choices, .. } => choices
            .iter()
            .find(|choice| choice.id.as_str() == "j12cqy0")
            .map(|choice| choice.availability.is_available()),
        _ => None,
    })
}

#[test]
fn condition_failures_are_transactional_and_typed() -> TestResult<()> {
    for (id, handler) in [
        ("missing_condition_handler_error_no_registered_handler", 0),
        ("condition_evaluation_error_handler_failure", 1),
        ("invalid_condition_result_error_wrong_result_type", 2),
    ] {
        let (mut app, handle) = app_with_surface()?;
        if handler == 1 {
            app.world_mut()
                .resource_mut::<ReciteConditions>()
                .register("trusts", |_, _| {
                    Err(ConditionEvaluationError::new(
                        "condition service unavailable",
                    ))
                });
        } else if handler == 2 {
            app.world_mut()
                .resource_mut::<ReciteConditions>()
                .register("trusts", |_, _| {
                    Ok(ConditionValue::EnumVariant("ready".to_owned()))
                });
        }
        let mut cursor = MessageCursor::<ReciteOutput>::default();
        let output = send(&mut app, &mut cursor, start(handle, None))?;
        assert_case_error(output, id)?;
        assert!(
            !app.world()
                .resource::<recite_bevy::ReciteOwner>()
                .has_active_session(),
            "{id}: failed initial batch must not publish an active session"
        );
    }
    Ok(())
}

#[test]
fn blocking_ack_and_stale_choice_use_published_categories() -> TestResult<()> {
    let (mut app, handle) = app_with_surface()?;
    register_trusts(&mut app, true);
    let mut cursor = MessageCursor::<ReciteOutput>::default();
    send(&mut app, &mut cursor, start(handle, None))?;
    let blocking = send(
        &mut app,
        &mut cursor,
        ReciteRequest::SelectChoice(ChoiceId::new("mkkr74x").expect("work choice")),
    )?;
    let ReciteOutputValue::Dialogue(events) = blocking.value else {
        panic!("blocking batch");
    };
    let effect = events
        .iter()
        .find_map(|event| match event {
            DialogueEvent::Effect(effect) => Some(effect.id.clone()),
            _ => None,
        })
        .expect("blocking effect");
    assert_case_error(
        send(
            &mut app,
            &mut cursor,
            ReciteRequest::AcknowledgeEffect {
                effect: EffectId::new("effect:wrong").expect("syntactically valid effect ID"),
                ack: EffectAck::Completed,
            },
        )?,
        "effect_acknowledgement_error_wrong_pending_effect_id",
    )?;
    send(
        &mut app,
        &mut cursor,
        ReciteRequest::AcknowledgeEffect {
            effect,
            ack: EffectAck::Completed,
        },
    )?;
    assert_case_error(
        send(
            &mut app,
            &mut cursor,
            ReciteRequest::SelectChoice(ChoiceId::new("mkkr74x").expect("stale choice")),
        )?,
        "stale_choice_error_after_prompt_transition",
    )?;
    Ok(())
}

#[test]
fn compiled_decode_snapshot_format_and_schema_mismatch_cases() -> TestResult<()> {
    let expected = scenario("asset_load_or_decode_error_truncated_messagepack")?;
    let decode = ReciteDialogueAsset::from_bytes(&[0x93, 0x01]);
    assert_eq!(
        decode.expect_err("truncated bytes rejected").code(),
        expected["steps"][0]["expect"]["error_category"]
    );

    let (mut app, handle) = app_with_surface()?;
    register_trusts(&mut app, false);
    let mut cursor = MessageCursor::<ReciteOutput>::default();
    send(&mut app, &mut cursor, start(handle.clone(), None))?;
    let saved = send(&mut app, &mut cursor, ReciteRequest::Snapshot)?;
    let ReciteOutputValue::Snapshot(snapshot) = saved.value else {
        panic!("snapshot");
    };
    send(&mut app, &mut cursor, ReciteRequest::End)?;
    assert_case_error(
        send(
            &mut app,
            &mut cursor,
            ReciteRequest::Restore(ReciteRestore::new(handle, vec![0x93, 0x01])),
        )?,
        "save_load_incompatibility_error_snapshot_format_mismatch",
    )?;

    let mut app = App::new();
    app.add_plugins((AssetPlugin::default(), RecitePlugin));
    register_trusts(&mut app, false);
    let first_schema =
        SchemaFingerprint::Fingerprint(ContentFingerprint::blake3(vec![1; 32]).expect("digest"));
    let second_schema =
        SchemaFingerprint::Fingerprint(ContentFingerprint::blake3(vec![2; 32]).expect("digest"));
    let first = app
        .world_mut()
        .resource_mut::<Assets<ReciteDialogueAsset>>()
        .add(fixture_asset_with_schema(RUNTIME_SURFACE, first_schema)?);
    let second = app
        .world_mut()
        .resource_mut::<Assets<ReciteDialogueAsset>>()
        .add(fixture_asset_with_schema(RUNTIME_SURFACE, second_schema)?);
    app.update();
    let mut cursor = MessageCursor::<ReciteOutput>::default();
    send(&mut app, &mut cursor, start(first, None))?;
    let saved = send(&mut app, &mut cursor, ReciteRequest::Snapshot)?;
    let ReciteOutputValue::Snapshot(schema_snapshot) = saved.value else {
        panic!("snapshot");
    };
    send(&mut app, &mut cursor, ReciteRequest::End)?;
    assert_case_restore(
        send(
            &mut app,
            &mut cursor,
            ReciteRequest::Restore(ReciteRestore::new(second, schema_snapshot)),
        )?,
        "schema_only_change_resumes_on_restore",
    )?;
    assert!(!snapshot.is_empty(), "expected some snapshot");
    Ok(())
}

#[test]
fn saves_restore_against_patched_revisions_like_the_reference_driver() -> TestResult<()> {
    const TEXT_EDITED: &str =
        "fixtures/recite/valid/adapter_conformance/runtime_surface_text_edited.recite";
    const CHANGED: &str =
        "fixtures/recite/valid/adapter_conformance/runtime_surface_changed.recite";
    for (id, fixture, options) in [
        (
            "text_edit_resumes_pending_prompt_on_restore",
            TEXT_EDITED,
            ResumeOptions::new(),
        ),
        (
            "exact_only_policy_falls_back_on_restore",
            TEXT_EDITED,
            ResumeOptions::exact_only(),
        ),
        (
            "reassigned_ids_fall_back_on_restore",
            CHANGED,
            ResumeOptions::new(),
        ),
    ] {
        let mut app = App::new();
        app.add_plugins((AssetPlugin::default(), RecitePlugin));
        register_trusts(&mut app, true);
        let base = app
            .world_mut()
            .resource_mut::<Assets<ReciteDialogueAsset>>()
            .add(fixture_asset(RUNTIME_SURFACE)?);
        let patched = app
            .world_mut()
            .resource_mut::<Assets<ReciteDialogueAsset>>()
            .add(fixture_asset(fixture)?);
        app.update();
        let mut cursor = MessageCursor::<ReciteOutput>::default();
        send(&mut app, &mut cursor, start(base, None))?;
        let ReciteOutputValue::Snapshot(snapshot) =
            send(&mut app, &mut cursor, ReciteRequest::Snapshot)?.value
        else {
            panic!("snapshot");
        };
        send(&mut app, &mut cursor, ReciteRequest::End)?;
        let mut restore = ReciteRestore::new(patched, snapshot);
        restore.options = options;
        let output = send(&mut app, &mut cursor, ReciteRequest::Restore(restore))?;
        let resumed_prompt = matches!(
            &output.value,
            ReciteOutputValue::Resumed { events, .. }
                if matches!(events.as_slice(), [DialogueEvent::Prompt { .. }])
        );
        let fell_back = matches!(output.value, ReciteOutputValue::ResumeFallback(_));
        assert_case_restore(output, id)?;
        assert!(resumed_prompt || fell_back, "{id}");
        assert_eq!(
            app.world().resource::<ReciteOwner>().has_active_session(),
            resumed_prompt,
            "{id}: only a resumed save leaves an active session"
        );
    }
    Ok(())
}

#[test]
fn plural_source_fallback_matches_reference_fixture_text() -> TestResult<()> {
    let case = scenario("plural_line_reference_driver_source_fallback")?;
    let fixture = case["steps"][0]["operation"]["fixture"]
        .as_str()
        .expect("fixture");
    let mut app = App::new();
    app.add_plugins((AssetPlugin::default(), RecitePlugin));
    app.world_mut()
        .resource_mut::<ReciteInterpolation>()
        .0
        .insert("count".to_owned(), ScalarValue::Integer(2));
    let handle = app
        .world_mut()
        .resource_mut::<Assets<ReciteDialogueAsset>>()
        .add(fixture_asset(fixture)?);
    app.update();
    let mut cursor = MessageCursor::<ReciteOutput>::default();
    let output = send(&mut app, &mut cursor, start(handle, None))?;
    let ReciteOutputValue::Dialogue(events) = output.value else {
        panic!("dialogue");
    };
    assert!(matches!(&events[0], DialogueEvent::Line(line) if line.text
        == case["steps"][3]["expect"]["line_text"].as_str().expect("expected line")));
    Ok(())
}
