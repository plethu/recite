use crate::support;

use recite_adapter::{
    AdapterErrorKind, DriverError, ReciteDialogueCatalog, RestoreOutcome, SessionDriver,
    StartRequest,
};
use recite_core::{ChoiceId, LocaleId};
use recite_runtime::resume::ResumeOptions;
use recite_runtime::{
    DialogueEvent, DialogueSessionOptions, EmptyDialogueContext, LocaleResolution,
};

use support::asset;

#[test]
fn missing_catalogue_entry_delivers_authored_source_text() -> Result<(), Box<dyn std::error::Error>>
{
    let asset = asset(":: start default\n> @ffee6p8\n  Authored source.\n-> END\n")?;
    let catalogue = ReciteDialogueCatalog::new();
    let mut request = StartRequest::new(&asset);
    request.options = DialogueSessionOptions::new().with_locale(LocaleId::new("fr-CA")?);
    let mut driver = SessionDriver::new();
    let events = driver.start(
        request,
        &EmptyDialogueContext,
        LocaleResolution::new().with_provider(&catalogue),
    )?;
    assert!(matches!(&events[0], DialogueEvent::Line(line) if line.text == "Authored source."));
    Ok(())
}

#[test]
fn prepared_begin_is_single_use_and_failed_encoding_rolls_back()
-> Result<(), Box<dyn std::error::Error>> {
    let asset = asset(":: start default\n> @ffee6p8\n  Hello.\n-> END\n")?;
    let mut driver = SessionDriver::new();
    driver.prepare(StartRequest::new(&asset))?;
    assert!(driver.is_prepared());
    let failure = driver.begin_with(&EmptyDialogueContext, LocaleResolution::new(), |_| {
        Err::<(), _>("encoding failed")
    });
    assert!(matches!(
        failure,
        Err(DriverError::Output("encoding failed"))
    ));
    assert!(driver.is_prepared());
    let events = driver.begin(&EmptyDialogueContext, LocaleResolution::new())?;
    assert!(matches!(&events[0], DialogueEvent::Line(line) if line.text == "Hello."));
    assert_eq!(
        driver
            .begin(&EmptyDialogueContext, LocaleResolution::new())
            .err()
            .map(|error| error.kind()),
        Some(AdapterErrorKind::SessionAlreadyActive)
    );
    Ok(())
}

#[test]
fn failed_start_leaves_owner_free_and_second_start_preserves_original()
-> Result<(), Box<dyn std::error::Error>> {
    let asset = asset(":: start default\n> @ffee6p8\n  Hello.\n-> END\n")?;
    let mut driver = SessionDriver::new();
    let result = driver.start_with(
        StartRequest::new(&asset),
        &EmptyDialogueContext,
        LocaleResolution::new(),
        |_| Err::<(), _>("encoder"),
    );
    assert!(matches!(result, Err(DriverError::Output("encoder"))));
    assert!(!driver.has_active_session());
    let initial = driver.start(
        StartRequest::new(&asset),
        &EmptyDialogueContext,
        LocaleResolution::new(),
    )?;
    let snapshot = driver.snapshot()?;
    assert_eq!(
        driver
            .start(
                StartRequest::new(&asset),
                &EmptyDialogueContext,
                LocaleResolution::new()
            )
            .err()
            .map(|error| error.kind()),
        Some(AdapterErrorKind::SessionAlreadyActive)
    );
    assert_eq!(driver.snapshot()?, snapshot);
    assert!(matches!(&initial[0], DialogueEvent::Line(line) if line.text == "Hello."));
    Ok(())
}

#[test]
fn restore_presents_prompt_and_reemits_blocking_effect() -> Result<(), Box<dyn std::error::Error>> {
    let prompt_asset =
        asset(":: start default\n> @ffee6p8\n  Pick.\n  ? @rthh7ab\n    Go.\n    -> END\n")?;
    let mut first = SessionDriver::new();
    let events = first.start(
        StartRequest::new(&prompt_asset),
        &EmptyDialogueContext,
        LocaleResolution::new(),
    )?;
    assert!(matches!(&events[..], [DialogueEvent::Prompt { .. }]));
    let snapshot = first.snapshot()?;
    let mut restored = SessionDriver::new();
    assert_eq!(
        resumed(restored.restore(
            &prompt_asset,
            &snapshot,
            &ResumeOptions::new(),
            &EmptyDialogueContext,
            LocaleResolution::new()
        )?),
        events
    );

    let effect_asset =
        asset(":: start default\n! blocking play_sound(chime)\n> @bqyvpqq\n  After.\n-> END\n")?;
    let mut effect_driver = SessionDriver::new();
    let first_events = effect_driver.start(
        StartRequest::new(&effect_asset),
        &EmptyDialogueContext,
        LocaleResolution::new(),
    )?;
    let effect_snapshot = effect_driver.snapshot()?;
    let mut restored_effect = SessionDriver::new();
    let reemitted = resumed(restored_effect.restore(
        &effect_asset,
        &effect_snapshot,
        &ResumeOptions::new(),
        &EmptyDialogueContext,
        LocaleResolution::new(),
    )?);
    assert_eq!(first_events, reemitted);
    Ok(())
}

#[test]
fn prior_prompt_choice_is_stale_only_after_committed_transition_and_restore()
-> Result<(), Box<dyn std::error::Error>> {
    let asset = asset(
        ":: start default\n? @ffee6p8\n  First.\n  -> later\n:: later\n? @rthh7ab\n  Second.\n  -> END\n",
    )?;
    let first = ChoiceId::new("ffee6p8")?;
    let second = ChoiceId::new("rthh7ab")?;
    let unknown = ChoiceId::new("missing_choice")?;
    let mut driver = SessionDriver::new();
    assert!(matches!(
        &driver.start(
            StartRequest::new(&asset),
            &EmptyDialogueContext,
            LocaleResolution::new()
        )?[..],
        [DialogueEvent::Prompt { .. }]
    ));
    let failed = driver.select_choice_with(
        first.clone(),
        &EmptyDialogueContext,
        LocaleResolution::new(),
        |_| Err::<(), _>("encode failed"),
    );
    assert!(matches!(failed, Err(DriverError::Output("encode failed"))));
    assert_eq!(
        driver
            .select_choice(
                second.clone(),
                &EmptyDialogueContext,
                LocaleResolution::new()
            )
            .err()
            .map(|error| error.kind()),
        Some(AdapterErrorKind::InvalidChoice),
        "failed encoder must not publish the next prompt ID"
    );
    assert_eq!(
        driver
            .select_choice(
                unknown.clone(),
                &EmptyDialogueContext,
                LocaleResolution::new()
            )
            .err()
            .map(|error| error.kind()),
        Some(AdapterErrorKind::InvalidChoice)
    );
    assert!(matches!(
        &driver.select_choice(
            first.clone(),
            &EmptyDialogueContext,
            LocaleResolution::new()
        )?[..],
        [DialogueEvent::Prompt { .. }]
    ));
    assert_eq!(
        driver
            .select_choice(
                first.clone(),
                &EmptyDialogueContext,
                LocaleResolution::new()
            )
            .err()
            .map(|error| error.kind()),
        Some(AdapterErrorKind::StaleChoice)
    );
    let snapshot = driver.snapshot()?;
    let mut restored = SessionDriver::new();
    assert!(matches!(
        &resumed(restored.restore(
            &asset,
            &snapshot,
            &ResumeOptions::new(),
            &EmptyDialogueContext,
            LocaleResolution::new()
        )?)[..],
        [DialogueEvent::Prompt { .. }]
    ));
    assert_eq!(
        restored
            .select_choice(first, &EmptyDialogueContext, LocaleResolution::new())
            .err()
            .map(|error| error.kind()),
        Some(AdapterErrorKind::StaleChoice)
    );
    assert_eq!(
        restored
            .select_choice(unknown, &EmptyDialogueContext, LocaleResolution::new())
            .err()
            .map(|error| error.kind()),
        Some(AdapterErrorKind::InvalidChoice)
    );
    driver.end_session()?;
    assert!(matches!(
        &driver.start(
            StartRequest::new(&asset),
            &EmptyDialogueContext,
            LocaleResolution::new()
        )?[..],
        [DialogueEvent::Prompt { .. }]
    ));
    assert_eq!(
        driver
            .select_choice(second, &EmptyDialogueContext, LocaleResolution::new())
            .err()
            .map(|error| error.kind()),
        Some(AdapterErrorKind::InvalidChoice),
        "restart must not retain prior observed IDs"
    );
    assert!(matches!(
        &driver.select_choice(
            ChoiceId::new("ffee6p8")?,
            &EmptyDialogueContext,
            LocaleResolution::new()
        )?[..],
        [DialogueEvent::Prompt { .. }]
    ));
    Ok(())
}

#[test]
fn failed_choice_and_ack_encoding_keep_session_checkpoint() -> Result<(), Box<dyn std::error::Error>>
{
    let prompt_asset =
        asset(":: start default\n> @ffee6p8\n  Pick.\n  ? @rthh7ab\n    Go.\n    -> END\n")?;
    let mut driver = SessionDriver::new();
    driver.start(
        StartRequest::new(&prompt_asset),
        &EmptyDialogueContext,
        LocaleResolution::new(),
    )?;
    let before = driver.snapshot()?;
    let choice = recite_core::ChoiceId::new("rthh7ab")?;
    let rejected = driver.select_choice_with(
        choice.clone(),
        &EmptyDialogueContext,
        LocaleResolution::new(),
        |_| Err::<(), _>("encode"),
    );
    assert!(matches!(rejected, Err(DriverError::Output("encode"))));
    assert_eq!(driver.snapshot()?, before);
    assert_ne!(
        driver.select_choice(choice, &EmptyDialogueContext, LocaleResolution::new())?,
        []
    );

    let effect_asset =
        asset(":: start default\n! blocking play_sound(chime)\n> @bqyvpqq\n  After.\n-> END\n")?;
    let mut effect_driver = SessionDriver::new();
    let events = effect_driver.start(
        StartRequest::new(&effect_asset),
        &EmptyDialogueContext,
        LocaleResolution::new(),
    )?;
    let effect_id = match &events[0] {
        DialogueEvent::Effect(effect) => effect.id.clone(),
        other => panic!("expected effect, got {other:?}"),
    };
    let before = effect_driver.snapshot()?;
    let rejected = effect_driver.acknowledge_effect_with(
        effect_id.clone(),
        recite_runtime::EffectAck::Completed,
        &EmptyDialogueContext,
        LocaleResolution::new(),
        |_| Err::<(), _>("encode"),
    );
    assert!(matches!(rejected, Err(DriverError::Output("encode"))));
    assert_eq!(effect_driver.snapshot()?, before);
    let resumed = effect_driver.acknowledge_effect(
        effect_id,
        recite_runtime::EffectAck::Completed,
        &EmptyDialogueContext,
        LocaleResolution::new(),
    )?;
    assert!(matches!(&resumed[0], DialogueEvent::Line(line) if line.text == "After."));
    Ok(())
}

fn resumed<T: std::fmt::Debug>(outcome: RestoreOutcome<T>) -> T {
    match outcome {
        RestoreOutcome::Resumed { output, .. } => output,
        other => panic!("expected a resumed session, got {other:?}"),
    }
}
