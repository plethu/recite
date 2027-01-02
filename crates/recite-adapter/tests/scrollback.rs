#[path = "scrollback/save.rs"]
mod save;

use std::{cell::Cell, num::NonZeroU64};

use recite_adapter::{
    AdapterErrorKind, DriverError, LoadedDialogue, ReciteDialogueCatalog, RestoreOutcome,
    SessionDriver, StartRequest,
    scrollback::{
        AuthoredText, DisplayedText, HistoryBranchId, Occurrence, Retention, Scrollback,
        ScrollbackError, ScrollbackSave,
    },
};
use recite_core::{ChoiceId, LocaleId, ScalarValue, compiled::CompiledAssetId};
use recite_runtime::{
    ChoiceEchoMode, ConditionQuery, ConditionValue, DialogueEvent, DialogueLine,
    DialogueSessionOptions, EffectAck, EmptyDialogueContext, LocaleResolution,
    localisation::InterpolationValues, resume::ResumeOptions,
};

use crate::support::asset;

type TestResult = Result<(), Box<dyn std::error::Error>>;

const SCENE: &str = r#"
:: station default speaker=porter
> bind=(name:string=$traveller) @greeting
  Welcome, {name}.
> @notice
  The night train is ready.
> @prompt
  Where are you headed?
  ? echo=selected_text @ask
    When does it leave?
    -> timetable
  ? requires=(has_ticket()) @board
    I'll board now.
    -> END
:: timetable
! blocking consult_clock()
-> station
"#;

fn branch(value: u64) -> HistoryBranchId {
    HistoryBranchId::new(NonZeroU64::new(value).expect("branch starts at one"))
}

#[test]
fn an_explicit_echo_survives_as_one_spoken_response() -> TestResult {
    let asset = asset(
        ":: start default\n? echo=line(reply) @agree\n  Agree.\n  -> END\n> @reply\n  Count me in.\n",
    )?;
    let mut driver = SessionDriver::new();
    let resolution = LocaleResolution::new();
    let events = driver.start(StartRequest::new(&asset), &EmptyDialogueContext, resolution)?;
    let [DialogueEvent::Prompt { choices, .. }] = events.as_slice() else {
        panic!("expected an offer");
    };
    let choice = &choices[0];
    let ChoiceEchoMode::ExplicitLine(echo) = &choice.echo else {
        panic!("expected an authored echo");
    };
    let (accepted, _) = driver.select_choice_for_scrollback(
        choice.id.clone(),
        &EmptyDialogueContext,
        resolution,
    )?;
    let mut history = Scrollback::new(branch(1), Retention::All);
    let slot = history.presentation();
    let spoken = DisplayedText::new("Count me in.", None);
    assert_ne!(spoken.text, choice.text);
    let selected = history.record_choice(slot, accepted, Some(echo.clone()), spoken.clone())?;
    assert_eq!(
        history.record_line(
            slot,
            CompiledAssetId::new(asset.asset_id()).unwrap(),
            echo.clone(),
            spoken.clone()
        ),
        Err(ScrollbackError::StalePresentation)
    );
    let save: ScrollbackSave = serde_json::from_slice(&serde_json::to_vec(&history.save())?)?;
    let restored = save.open(branch(2), Retention::All)?;
    assert_eq!(restored.forward(None, 2)?.count(), 1);
    let decision = restored.previous_decision(None)?.expect("saved response");
    assert_eq!(decision.occurrence(), selected);
    assert_eq!(decision.displayed(), &spoken);
    assert!(matches!(
        decision.authored(),
        AuthoredText::Choice { id, echo_line: Some(line), .. } if id == &choice.id && line == echo
    ));
    Ok(())
}

fn line(
    log: &mut Scrollback,
    asset: &LoadedDialogue,
    line: &DialogueLine,
    locale: Option<&LocaleId>,
    name: &str,
) -> Result<Occurrence, ScrollbackError> {
    let mut displayed = DisplayedText::new(&line.text, locale.cloned());
    displayed.speaker = Some(name.to_owned());
    displayed.voice = locale.map(|locale| format!("{}-{}", line.id, locale));
    log.record_line(
        log.presentation(),
        CompiledAssetId::new(asset.asset_id()).unwrap(),
        line.id.clone(),
        displayed,
    )
}

#[test]
fn captures_presented_batches_and_choices_across_locales_and_restore() -> TestResult {
    let asset = asset(SCENE)?;
    let asset_id = CompiledAssetId::new(asset.asset_id())?;
    let fr = LocaleId::new("fr")?;
    let en = LocaleId::new("en")?;
    let mut catalog = ReciteDialogueCatalog::new();
    catalog.insert(&fr, "greeting", "Welcome, {name}.", "Bienvenue, {name}.")?;
    catalog.insert(&fr, "ask", "When does it leave?", "Quand part-il ?")?;
    let mut values = InterpolationValues::new();
    values.insert("traveller".to_owned(), ScalarValue::from("Ada"));
    let french = LocaleResolution::new()
        .with_provider(&catalog)
        .with_values(&values);
    let queries = Cell::new(0);
    let context = |query: ConditionQuery<'_>| {
        assert_eq!(query.function(), "has_ticket");
        queries.set(queries.get() + 1);
        Ok(ConditionValue::Bool(false))
    };
    let mut log = Scrollback::new(branch(1), Retention::All);
    let mut driver = SessionDriver::new();
    let mut request = StartRequest::new(&asset);
    request.options = DialogueSessionOptions::new().with_locale(fr.clone());
    let events = driver.start(request, &context, french)?;
    let [
        DialogueEvent::Line(greeting),
        DialogueEvent::Line(notice),
        DialogueEvent::Prompt {
            line: Some(lead),
            choices,
        },
    ] = events.as_slice()
    else {
        panic!("two queued lines and an attached prompt lead-in: {events:?}");
    };
    assert!(log.backward(None, 10)?.next().is_none());
    let old_presentation = log.presentation();
    let first = line(&mut log, &asset, greeting, Some(&fr), "La contrôleuse")?;
    assert_eq!(log.forward(None, 10)?.count(), 1);
    line(&mut log, &asset, notice, Some(&fr), "La contrôleuse")?;
    let lead_presentation = log.presentation();
    let lead_id = line(&mut log, &asset, lead, Some(&fr), "La contrôleuse")?;

    let refreshed = driver.recheck_prompt(&context, french)?;
    assert!(matches!(&refreshed[..], [DialogueEvent::Prompt { .. }]));
    assert_eq!(
        log.record_line(
            lead_presentation,
            asset_id.clone(),
            lead.id.clone(),
            DisplayedText::new(&lead.text, Some(fr.clone()))
        ),
        Err(ScrollbackError::StalePresentation)
    );

    let snapshot = driver.snapshot()?;
    let saved_log = serde_json::to_vec(&log.save())?;
    let rejected = driver.select_choice_for_scrollback(ChoiceId::new("board")?, &context, french);
    assert_eq!(
        rejected.unwrap_err().kind(),
        AdapterErrorKind::UnavailableChoice
    );
    let answer = &choices[0];
    assert_eq!(answer.echo, ChoiceEchoMode::SelectedText);
    let failed_output = driver.select_choice_with(answer.id.clone(), &context, french, |_| {
        Err::<(), _>("output")
    });
    assert!(matches!(failed_output, Err(DriverError::Output("output"))));
    assert_eq!(driver.snapshot()?, snapshot);
    assert_eq!(serde_json::to_vec(&log.save())?, saved_log);
    assert!(log.previous_decision(None)?.is_none());

    let (accepted, delivered) =
        driver.select_choice_for_scrollback(answer.id.clone(), &context, french)?;
    let [DialogueEvent::Effect(effect)] = delivered.as_slice() else {
        panic!("blocking effect");
    };
    let choice_presentation = log.presentation();
    let choice = log.record_choice(
        choice_presentation,
        accepted,
        None,
        DisplayedText::new(&answer.text, Some(fr.clone())),
    )?;
    assert_eq!(log.previous_decision(None)?.unwrap().occurrence(), choice);
    assert_eq!(log.get(choice)?.displayed().text, "Quand part-il ?");
    assert_eq!(
        log.record_line(
            choice_presentation,
            asset_id.clone(),
            lead.id.clone(),
            DisplayedText::new(&answer.text, Some(fr.clone()))
        ),
        Err(ScrollbackError::StalePresentation),
    );
    assert!(log.previous_decision(Some(choice))?.is_none());
    assert!(
        matches!(log.get(choice)?.authored(), AuthoredText::Choice { asset, id, echo_line: None }
        if asset == &asset_id && id == &answer.id)
    );

    values.insert("traveller".to_owned(), ScalarValue::from("Kim"));
    let current = LocaleResolution::new().with_values(&values);
    let next =
        driver.acknowledge_effect(effect.id.clone(), EffectAck::Completed, &context, current)?;
    let [DialogueEvent::Line(repeat), ..] = next.as_slice() else {
        panic!("revisited station");
    };
    let second = line(&mut log, &asset, repeat, None, "Night porter")?;
    assert_ne!(first, second);
    assert_eq!(log.get(first)?.authored(), log.get(second)?.authored());
    assert_eq!(log.get(first)?.displayed().text, "Bienvenue, Ada.");
    assert_eq!(log.get(second)?.displayed().text, "Welcome, Kim.");
    assert_eq!(
        log.get(first)?.displayed().speaker.as_deref(),
        Some("La contrôleuse")
    );
    assert_eq!(
        log.get(first)?.displayed().voice.as_deref(),
        Some("greeting-fr")
    );
    assert_eq!(log.get(second)?.displayed().locale, None);

    let runtime_save = driver.snapshot()?;
    let mut restored_driver = SessionDriver::new();
    let RestoreOutcome::Resumed { output, .. } = restored_driver.restore(
        &asset,
        &runtime_save,
        &ResumeOptions::new(),
        &context,
        current,
    )?
    else {
        panic!("runtime snapshot loads independently");
    };
    assert!(matches!(&output[..], [DialogueEvent::Prompt { .. }]));

    catalog.insert(&en, "greeting", "Welcome, {name}.", "Good evening, {name}.")?;
    let mut english_driver = SessionDriver::new();
    let mut request = StartRequest::new(&asset);
    request.options = DialogueSessionOptions::new().with_locale(en.clone());
    let english = current.with_provider(&catalog);
    let events = english_driver.start(request, &context, english)?;
    let [DialogueEvent::Line(greeting), ..] = events.as_slice() else {
        panic!("localized English greeting");
    };
    let english_greeting = line(&mut log, &asset, greeting, Some(&en), "Porter")?;
    assert_eq!(
        log.get(english_greeting)?.displayed().text,
        "Good evening, Kim."
    );

    let before_reads = queries.get();
    let bytes = rmp_serde::to_vec_named(&log.save())?;
    let saved: ScrollbackSave = rmp_serde::from_slice(&bytes)?;
    let mut restored = saved.open(branch(2), Retention::All)?;
    assert_eq!(
        restored.forward(None, 10)?.collect::<Vec<_>>(),
        log.forward(None, 10)?.collect::<Vec<_>>()
    );
    let replayed: Vec<_> = restored
        .backward(Some(second), 2)?
        .map(|item| &item.displayed().text)
        .collect();
    assert_eq!(replayed, ["Quand part-il ?", "Where are you headed?"]);
    assert_eq!(
        restored
            .forward(Some(lead_id), 2)?
            .map(|item| item.occurrence())
            .collect::<Vec<_>>(),
        [choice, second]
    );
    assert_eq!(
        restored
            .previous_decision(Some(second))?
            .unwrap()
            .occurrence(),
        choice
    );
    assert_eq!(restored_driver.snapshot()?, runtime_save);
    assert_eq!(queries.get(), before_reads);

    assert_eq!(
        restored.record_line(
            old_presentation,
            asset_id,
            greeting.id.clone(),
            DisplayedText::new("stale callback", None)
        ),
        Err(ScrollbackError::StalePresentation)
    );
    restored.set_retention(Retention::Latest { max_entries: 1 });
    assert!(matches!(
        restored.forward(Some(first), 10),
        Err(ScrollbackError::StaleOccurrence)
    ));
    assert!(matches!(
        restored.backward(Some(choice), 10),
        Err(ScrollbackError::StaleOccurrence)
    ));
    assert_eq!(restored.previous_decision(None)?, None);
    assert_eq!(
        restored
            .get(english_greeting)?
            .displayed()
            .speaker
            .as_deref(),
        Some("Porter")
    );
    Ok(())
}
