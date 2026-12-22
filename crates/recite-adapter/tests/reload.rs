#![cfg(test)]
//! The shared driver moves a running session onto a rebuilt asset.

use std::cell::Cell;

use recite_adapter::{
    AdapterErrorKind, DriverError, LoadedDialogue, ReciteDialogueCatalog, ReloadOutcome,
    ReloadRequest, SessionDriver, StartRequest,
};
use recite_core::{ChoiceId, LineId, LocaleId};
use recite_runtime::{
    ConditionEvaluationError, ConditionQuery, ConditionValue, DialogueEvent,
    DialogueSessionOptions, EffectAck, LocaleResolution,
    resume::{PromptResume, ResumeFallbackReason, ResumeLevel, ResumeReport},
};

use crate::support::asset;

type TestResult = Result<(), Box<dyn std::error::Error>>;

const SCENE: &str = concat!(
    ":: start default speaker=guard\n",
    "> @halt\n",
    "  Halt.\n",
    "-> gate\n",
    ":: gate speaker=guard\n",
    "! immediate bang(gate)\n",
    "> @who\n",
    "  Who goes there?\n",
    "? @friend\n",
    "  A friend.\n",
    "  -> lift\n",
    "? @nobody\n",
    "  Nobody.\n",
    "  -> END\n",
    ":: lift\n",
    "> @up\n",
    "  Up it goes.\n",
    "! blocking raise(gate)\n",
    "> @through\n",
    "  Through you go.\n",
    "-> END\n",
);

fn yes(_: ConditionQuery<'_>) -> Result<ConditionValue, ConditionEvaluationError> {
    Ok(ConditionValue::Bool(true))
}

fn started(source: &str) -> Result<SessionDriver, Box<dyn std::error::Error>> {
    let base = asset(source)?;
    let mut driver = SessionDriver::new();
    driver.start(StartRequest::new(&base), &yes, LocaleResolution::new())?;
    Ok(driver)
}

fn choose(driver: &mut SessionDriver, choice: &str) -> Result<Vec<DialogueEvent>, String> {
    let choice = ChoiceId::new(choice).map_err(|error| error.to_string())?;
    driver
        .select_choice(choice, &yes, LocaleResolution::new())
        .map_err(|error| error.to_string())
}

fn reload(
    driver: &mut SessionDriver,
    asset: &LoadedDialogue,
    shown: &[&str],
) -> ReloadOutcome<Vec<DialogueEvent>> {
    let shown: Vec<_> = shown
        .iter()
        .map(|line| LineId::new(*line).expect("line"))
        .collect();
    let mut request = ReloadRequest::new(asset);
    request.shown_lines = &shown;
    driver
        .reload(request, &yes, LocaleResolution::new())
        .expect("reloads")
}

fn moved(outcome: ReloadOutcome<Vec<DialogueEvent>>) -> (ResumeReport, Vec<DialogueEvent>) {
    match outcome {
        ReloadOutcome::Reloaded { report, output } => (report, output),
        other => panic!("expected a move, got {other:?}"),
    }
}

/// Each line's speaker and text, then each choice's text.
fn read(events: &[DialogueEvent]) -> Vec<String> {
    let mut read = Vec::new();
    for event in events {
        match event {
            DialogueEvent::Line(line) => {
                let speaker = line
                    .speaker
                    .as_ref()
                    .map_or("-", |speaker| speaker.as_str());
                read.push(format!("{speaker}: {}", line.text));
            }
            DialogueEvent::Prompt { line, choices } => {
                read.extend(line.iter().map(|line| format!("prompt: {}", line.text)));
                read.extend(choices.iter().map(|choice| format!("? {}", choice.text)));
            }
            other => read.push(format!("{other:?}")),
        }
    }
    read
}

#[test]
fn what_is_on_screen_comes_back_as_it_reads_now() -> TestResult {
    let mut driver = started(SCENE)?;
    let edited = asset(
        &SCENE
            .replace(
                ":: start default speaker=guard",
                ":: start default speaker=captain",
            )
            .replace("  Halt.", "  Stop!")
            .replace("  A friend.", "  Only me."),
    )?;

    let (report, output) = moved(reload(&mut driver, &edited, &["halt", "who"]));

    assert_eq!(report.level, ResumeLevel::TextEdited);
    assert_eq!(report.prompt, PromptResume::Kept);
    assert_eq!(
        read(&output),
        [
            "captain: Stop!",
            "guard: Who goes there?",
            "? Only me.",
            "? Nobody."
        ]
    );
    assert_eq!(
        reload(&mut driver, &edited, &["halt", "who"]),
        ReloadOutcome::Unchanged
    );
    Ok(())
}

#[test]
fn lines_since_removed_are_left_out_and_return_when_restored() -> TestResult {
    let mut driver = started(SCENE)?;
    let without = asset(&SCENE.replace("> @halt\n  Halt.\n", ""))?;
    let (_, output) = moved(reload(&mut driver, &without, &["halt", "who"]));
    assert_eq!(
        read(&output),
        ["guard: Who goes there?", "? A friend.", "? Nobody."]
    );

    let (_, output) = moved(reload(&mut driver, &asset(SCENE)?, &["halt", "who"]));
    assert_eq!(read(&output)[0], "guard: Halt.");
    Ok(())
}

#[test]
fn a_line_is_found_again_after_its_block_is_renamed() -> TestResult {
    let mut driver = started(SCENE)?;
    let renamed = asset(
        &SCENE
            .replace(
                ":: start default speaker=guard",
                ":: arrival default speaker=captain",
            )
            .replace("  Halt.", "  Stop!"),
    )?;
    let (report, output) = moved(reload(&mut driver, &renamed, &["halt", "who"]));
    assert_eq!(report.level, ResumeLevel::UnchangedBlock);
    assert_eq!(read(&output)[0], "captain: Stop!");
    Ok(())
}

#[test]
fn a_nested_prompt_comes_back_in_the_sessions_language() -> TestResult {
    let source = concat!(
        ":: start default\n",
        ":if raining()\n",
        "  > @wet\n",
        "    You're soaked.\n",
        "  ? @dry\n",
        "    Any towels?\n",
        "    -> END\n",
    );
    let mut catalog = ReciteDialogueCatalog::default();
    let locale = LocaleId::new("fr")?;
    catalog.import_po(
        &locale,
        "fr.po",
        concat!(
            "msgid \"\"\nmsgstr \"\"\n\"Content-Type: text/plain; charset=UTF-8\\n\"\n\n",
            "msgctxt \"wet\"\nmsgid \"Look at you, soaked.\"\nmsgstr \"Tout trempé.\"\n\n",
            "msgctxt \"dry\"\nmsgid \"Any towels?\"\nmsgstr \"Une serviette ?\"\n",
        ),
    )?;
    let resolution = LocaleResolution::new().with_provider(&catalog);
    let base = asset(source)?;
    let mut request = StartRequest::new(&base);
    request.options = DialogueSessionOptions::new().with_locale(locale);
    let mut driver = SessionDriver::new();
    driver.start(request, &yes, resolution)?;

    let edited = asset(&source.replace("You're soaked.", "Look at you, soaked."))?;
    let shown = [LineId::new("wet")?];
    let mut request = ReloadRequest::new(&edited);
    request.shown_lines = &shown;
    let outcome = driver.reload(request, &yes, resolution)?;

    assert_eq!(
        read(&moved(outcome).1),
        ["-: Tout trempé.", "? Une serviette ?"]
    );
    Ok(())
}

#[test]
fn a_blocking_effect_keeps_waiting_and_plays_on_in_the_new_revision() -> TestResult {
    let mut driver = started(SCENE)?;
    let events = choose(&mut driver, "friend")?;
    let Some(DialogueEvent::Effect(effect)) = events.last() else {
        panic!("expected the gate to be raised, got {events:?}");
    };
    let edited = asset(
        &SCENE
            .replace("  Up it goes.", "  Heave!")
            .replace("  Through you go.", "  Mind your head."),
    )?;

    let (report, output) = moved(reload(&mut driver, &edited, &["up"]));

    assert_eq!(report.prompt, PromptResume::None);
    assert_eq!(read(&output), ["-: Heave!"]);
    let rest = driver.acknowledge_effect(
        effect.id.clone(),
        EffectAck::Completed,
        &yes,
        LocaleResolution::new(),
    )?;
    assert_eq!(read(&rest)[0], "-: Mind your head.");
    Ok(())
}

#[test]
fn a_changed_prompt_asks_the_game_again_and_offers_its_new_choices() -> TestResult {
    let mut driver = started(SCENE)?;
    let edited = asset(&SCENE.replace(
        "? @nobody\n",
        "? requires=(knows_password()) @password\n  Swordfish.\n  -> lift\n? @nobody\n",
    ))?;
    let asked = Cell::new(0);
    let context = |query: ConditionQuery<'_>| {
        asked.set(asked.get() + 1);
        yes(query)
    };

    let outcome = driver.reload(
        ReloadRequest::new(&edited),
        &context,
        LocaleResolution::new(),
    )?;

    assert_eq!(moved(outcome).0.prompt, PromptResume::Reevaluated);
    assert_eq!(asked.get(), 1);
    assert_eq!(read(&choose(&mut driver, "password")?)[0], "-: Up it goes.");
    Ok(())
}

#[test]
fn a_removed_place_keeps_the_old_revision_playing_until_one_fits() -> TestResult {
    let mut driver = started(SCENE)?;
    let renamed = asset(
        &SCENE
            .replace(":: gate", ":: portcullis")
            .replace("-> gate", "-> portcullis"),
    )?;

    let ReloadOutcome::Fallback(fallback) = reload(&mut driver, &renamed, &["halt", "who"]) else {
        panic!("the block is gone");
    };

    assert_eq!(fallback.reason, ResumeFallbackReason::BlockRemoved);
    let base = asset(SCENE)?;
    assert_eq!(
        driver.active_asset().map(LoadedDialogue::content_identity),
        Some(base.content_identity())
    );
    let edited = asset(&SCENE.replace("  Up it goes.", "  Heave!"))?;
    moved(reload(&mut driver, &edited, &["halt", "who"]));
    assert_eq!(read(&choose(&mut driver, "friend")?)[0], "-: Heave!");
    Ok(())
}

#[test]
fn a_reload_that_fails_changes_nothing() -> TestResult {
    let mut driver = started(SCENE)?;
    let before = driver.snapshot()?;
    let unanswered = asset(&SCENE.replace(
        "> @halt\n  Halt.",
        "> bind=(name:string=$name) @halt\n  Halt, {name}.",
    ))?;
    let shown = [LineId::new("halt")?];
    let mut request = ReloadRequest::new(&unanswered);
    request.shown_lines = &shown;
    let error = driver
        .reload(request, &yes, LocaleResolution::new())
        .expect_err("the game supplies no name");
    assert_eq!(error.kind(), AdapterErrorKind::Localisation);
    assert_eq!(driver.snapshot()?, before);

    let edited = asset(&SCENE.replace("  Halt.", "  Stop!"))?;
    let refused = driver.reload_with(
        ReloadRequest::new(&edited),
        &yes,
        LocaleResolution::new(),
        |_| Err::<(), _>("full"),
    );
    assert!(matches!(refused, Err(DriverError::Output("full"))));
    assert_eq!(driver.snapshot()?, before);
    Ok(())
}

#[test]
fn sessions_with_nothing_to_show_stay_quiet() -> TestResult {
    let edited = asset(&SCENE.replace("  Halt.", "  Stop!"))?;
    let mut idle = SessionDriver::new();
    let error = idle
        .reload(ReloadRequest::new(&edited), &yes, LocaleResolution::new())
        .expect_err("no session");
    assert_eq!(error.kind(), AdapterErrorKind::NoActiveSession);

    let mut ended = started(SCENE)?;
    choose(&mut ended, "nobody")?;
    assert_eq!(reload(&mut ended, &edited, &[]), ReloadOutcome::Unchanged);

    let mut prepared = SessionDriver::new();
    prepared.prepare(StartRequest::new(&asset(SCENE)?))?;
    assert_eq!(moved(reload(&mut prepared, &edited, &[])).1, []);
    assert!(prepared.is_prepared());
    let events = prepared.begin(&yes, LocaleResolution::new())?;
    assert_eq!(read(&events)[0], "guard: Stop!");
    Ok(())
}
