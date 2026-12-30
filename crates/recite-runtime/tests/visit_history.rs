use std::error::Error;

use recite_compiler::compile::{CompileInput, CompileOptions, CompileRequest};
use recite_core::{
    compiled::{CompiledAssetId, CompiledDialogue, CompilerVersion, SourceMapId},
    schema::load_schema_manifest_str,
};
use recite_runtime::{DialogueEffectRequest, DialogueEvent, EffectMode};

#[path = "../examples/visit_history/desk.rs"]
mod desk;

use desk::{Desk, DeskHistory};

fn harbour_asset() -> Result<CompiledDialogue, Box<dyn Error>> {
    let schema = load_schema_manifest_str(
        "visit_history.json",
        include_str!("../../../fixtures/schema/valid/visit_history.json"),
    )
    .schema
    .expect("valid harbour schema");
    let report = CompileRequest::new(
        [CompileInput::new(
            "visit_history.recite",
            include_str!("../../../fixtures/recite/valid/visit_history.recite"),
        )],
        CompileOptions::new(
            CompilerVersion::new(env!("CARGO_PKG_VERSION"))?,
            CompiledAssetId::new("harbour.recitec")?,
            SourceMapId::new("harbour.map")?,
            schema.canonical_fingerprint(),
        ),
        Some(&schema),
    )
    .asset()?;
    assert!(report.diagnostics.is_empty(), "{:?}", report.diagnostics);
    Ok(report.asset.expect("compiled harbour dialogue").dialogue)
}

fn blocking(event: DialogueEvent, function: &str) -> DialogueEffectRequest {
    let DialogueEvent::Effect(effect) = event else {
        panic!("expected {function}, got {event:?}");
    };
    assert_eq!(effect.mode, EffectMode::Blocking);
    assert_eq!(effect.function, function);
    effect
}

fn line_id(event: DialogueEvent, id: &str) {
    assert!(matches!(event, DialogueEvent::Line(line) if line.id.as_str() == id));
}

fn prompt(event: DialogueEvent, expected: &[(&str, bool)]) {
    let DialogueEvent::Prompt { choices, .. } = event else {
        panic!("expected a prompt, got {event:?}");
    };
    let rows: Vec<_> = choices
        .iter()
        .map(|choice| (choice.id.as_str(), choice.availability.is_available()))
        .collect();
    assert_eq!(rows, expected);
}

const CHART_OFFER: &[(&str, bool)] = &[("ask_chart", true), ("skip_chart", true)];
const QUESTIONS: &[(&str, bool)] = &[
    ("ask_beacon", true),
    ("ask_crossing", true),
    ("return_to_desk", true),
    ("leave_desk", true),
];
const AFTER_BEACON: &[(&str, bool)] = &[
    ("ask_beacon", false),
    ("ask_crossing", true),
    ("return_to_desk", true),
    ("leave_desk", true),
];

#[test]
fn visit_history_survives_loading_a_prompt_and_resets_for_a_new_game() -> Result<(), Box<dyn Error>>
{
    let asset = harbour_asset()?;
    let mut desk = Desk::start(&asset, DeskHistory::default())?;
    let first_visit = blocking(desk.next()?, "record_desk_visit");
    desk.complete_pending()?;
    line_id(desk.next()?, "harbour_first");
    prompt(desk.next()?, CHART_OFFER);

    blocking(desk.choose("ask_chart")?, "remember_topic");
    desk.complete_pending()?;
    line_id(desk.next()?, "chart_answer");
    prompt(desk.next()?, QUESTIONS);
    blocking(desk.choose("ask_beacon")?, "remember_topic");
    desk.complete_pending()?;
    line_id(desk.next()?, "beacon_answer");
    prompt(desk.next()?, AFTER_BEACON);

    let mut loaded = Desk::restore(&asset, &desk.save()?)?;
    prompt(loaded.next()?, AFTER_BEACON);
    assert_eq!(loaded.history.visits, 1);
    assert_eq!(
        loaded.history.topics,
        ["beacon".to_owned(), "chart".to_owned()].into()
    );
    blocking(loaded.choose("return_to_desk")?, "record_desk_visit");
    loaded.complete_pending()?;
    line_id(loaded.next()?, "harbour_return");
    prompt(loaded.next()?, AFTER_BEACON);
    assert_eq!(loaded.history.visits, 2);
    assert!(matches!(
        loaded.choose("leave_desk")?,
        DialogueEvent::End { .. }
    ));

    let mut new_game = Desk::start(&asset, DeskHistory::default())?;
    assert_eq!(blocking(new_game.next()?, "record_desk_visit"), first_visit);
    new_game.complete_pending()?;
    assert!(new_game.history.topics.is_empty());
    assert_eq!(new_game.history.visits, 1);
    line_id(new_game.next()?, "harbour_first");
    prompt(new_game.next()?, CHART_OFFER);
    prompt(new_game.choose("skip_chart")?, QUESTIONS);
    Ok(())
}

#[test]
fn visit_history_replays_an_applied_pending_effect_and_counts_the_next_arrival()
-> Result<(), Box<dyn Error>> {
    let asset = harbour_asset()?;
    let mut desk = Desk::start(&asset, DeskHistory::default())?;
    let first_visit = blocking(desk.next()?, "record_desk_visit");
    desk.apply_pending()?;
    let mut loaded = Desk::restore(&asset, &desk.save()?)?;

    assert_eq!(blocking(loaded.next()?, "record_desk_visit"), first_visit);
    loaded.complete_pending()?;
    assert_eq!(loaded.history.visits, 1);
    line_id(loaded.next()?, "harbour_first");
    prompt(loaded.next()?, CHART_OFFER);
    prompt(loaded.choose("skip_chart")?, QUESTIONS);

    let later_visit = blocking(loaded.choose("return_to_desk")?, "record_desk_visit");
    assert_ne!(later_visit.id, first_visit.id);
    loaded.complete_pending()?;
    assert_eq!(loaded.history.visits, 2);
    line_id(loaded.next()?, "harbour_return");
    prompt(loaded.next()?, CHART_OFFER);

    // A new session in the same game can emit the first session's effect ID.
    let mut another_session = Desk::start(&asset, loaded.history)?;
    assert_eq!(
        blocking(another_session.next()?, "record_desk_visit"),
        first_visit
    );
    another_session.complete_pending()?;
    assert_eq!(another_session.history.visits, 3);
    Ok(())
}
