//! A fixture answer written as a list answers each ask in turn.

use std::path::Path;

use recite_compiler::authoring::{FixtureIdentity, Observation, RunFailure, RunOutcome};
use recite_compiler::compile::{CompileInput, CompileOptions, compile_inputs};
use recite_core::ChoiceId;
use recite_core::compiled::{
    CompiledAssetId, CompiledDialogue, CompilerVersion, SchemaFingerprint, SourceMapId,
    canonical_source_fingerprint,
};
use recite_fixture::{RuntimeFixture, observe_coverage};

/// A hub that returns to its own menu, with a once-only greeting the game tracks.
const HUB: &str = concat!(
    ":: hub default\n",
    ":if greeted()\n",
    "  > @again\n",
    "    Back so soon?\n",
    ":else\n",
    "  > @hello\n",
    "    Captain's office.\n",
    "> @menu\n",
    "  What do you need?\n",
    "  ? @ask_mill\n",
    "    About the mill.\n",
    "    -> hub\n",
    "  ? @ask_orla\n",
    "    About Orla.\n",
    "    -> hub\n",
    "  ? @leave\n",
    "    Nothing.\n",
    "    -> END\n",
);

/// A desk the player can come back to, with a once-only question. Each pass asks `asked(mill)`
/// twice: once for the greeting and once for the question's guard.
const DESK: &str = concat!(
    ":: desk default\n",
    ":if asked(mill)\n",
    "  > @back\n",
    "    You again.\n",
    "> @offer\n",
    "  Anything else?\n",
    "  ? requires=(not asked(mill)) @ask_mill\n",
    "    The mill.\n",
    "    -> desk\n",
    "  ? @bye\n",
    "    Bye.\n",
    "    -> END\n",
);

fn compile(scene: &str) -> CompiledDialogue {
    let report = compile_inputs(
        [CompileInput::new("scenes/scene.recite", scene)],
        CompileOptions::new(
            CompilerVersion::new("0.1.0").expect("version"),
            CompiledAssetId::new("build/hub.recitec").expect("asset id"),
            SourceMapId::new("build/hub.recitec.map").expect("map id"),
            SchemaFingerprint::NoSchema,
        ),
    )
    .expect("compile does not hard fail");
    assert!(report.diagnostics.is_empty(), "{:?}", report.diagnostics);
    report.asset.expect("asset").dialogue
}

fn run(source: &str) -> (RunOutcome, Vec<Observation>) {
    run_scene(HUB, "hub", source)
}

fn run_scene(scene: &str, start: &str, source: &str) -> (RunOutcome, Vec<Observation>) {
    let fixture = RuntimeFixture::parse(Path::new("fixtures/hub.toml"), source).expect("fixture");
    let identity = FixtureIdentity {
        path: "fixtures/hub.toml".to_owned(),
        fingerprint: canonical_source_fingerprint(source),
        locale: None,
        catalogues: Vec::new(),
    };
    let run =
        observe_coverage(&compile(scene), start, &fixture, identity, None, 1_000).expect("run");
    (run.outcome, run.observations)
}

fn selected(observations: &[Observation]) -> Vec<&str> {
    observations
        .iter()
        .filter_map(|observation| match observation {
            Observation::Selected(choice) => Some(choice.as_str()),
            _ => None,
        })
        .collect()
}

fn delivered(observations: &[Observation]) -> Vec<&str> {
    observations
        .iter()
        .filter_map(|observation| match observation {
            Observation::Line(line) => Some(line.as_str()),
            _ => None,
        })
        .collect()
}

#[test]
fn a_hub_runs_to_its_end_taking_one_listed_answer_per_ask() {
    let (outcome, observations) = run(concat!(
        "[conditions]\n",
        "\"greeted()\" = [false, true, true]\n",
        "[choices]\n",
        "menu = [\"ask_mill\", \"ask_orla\", \"leave\"]\n",
    ));
    assert_eq!(outcome, RunOutcome::Completed);
    assert_eq!(selected(&observations), ["ask_mill", "ask_orla", "leave"]);
    assert_eq!(
        delivered(&observations),
        ["hello", "menu", "again", "menu", "again", "menu"]
    );
}

#[test]
fn a_single_answer_still_answers_every_ask() {
    let (outcome, observations) = run(concat!(
        "[conditions]\n",
        "\"greeted()\" = true\n",
        "[choices]\n",
        "menu = [\"ask_orla\", \"leave\"]\n",
    ));
    assert_eq!(outcome, RunOutcome::Completed);
    assert_eq!(delivered(&observations), ["again", "menu", "again", "menu"]);
}

#[test]
fn an_ask_past_the_end_of_a_list_stops_the_run_and_names_the_key() {
    let (outcome, observations) = run(concat!(
        "[conditions]\n",
        "\"greeted()\" = true\n",
        "[choices]\n",
        "menu = [\"ask_mill\", \"ask_orla\"]\n",
    ));
    assert_eq!(
        outcome,
        RunOutcome::Failed(RunFailure::ChoiceAnswersUsedUp {
            key: "menu".to_owned(),
            answers: 2,
        })
    );
    assert!(!observations.contains(&Observation::Selected(ChoiceId::new("leave").expect("id"))));

    let (outcome, _) = run(concat!(
        "[conditions]\n",
        "\"greeted()\" = [false]\n",
        "[choices]\n",
        "menu = [\"ask_mill\", \"leave\"]\n",
    ));
    assert_eq!(
        outcome,
        RunOutcome::Failed(RunFailure::ConditionAnswersUsedUp {
            query: "greeted()".to_owned(),
            answers: 1,
        })
    );
}

#[test]
fn an_empty_list_answers_nothing_and_is_refused() {
    let error = RuntimeFixture::parse(Path::new("fixtures/hub.toml"), "[choices]\nmenu = []\n")
        .expect_err("an empty list is refused");
    assert!(
        error
            .to_string()
            .contains("a list of answers needs at least one answer"),
        "{error}"
    );
}

#[test]
fn every_ask_takes_the_next_answer_even_within_one_pass() {
    let (outcome, observations) = run_scene(
        DESK,
        "desk",
        concat!(
            "[conditions]\n",
            "\"asked(mill)\" = [false, false, true, true]\n",
            "[choices]\n",
            "desk = [\"ask_mill\", \"bye\"]\n",
        ),
    );
    assert_eq!(outcome, RunOutcome::Completed);
    assert_eq!(selected(&observations), ["ask_mill", "bye"]);
    assert_eq!(delivered(&observations), ["offer", "back", "offer"]);

    // One answer per pass gives the guard the second visit's answer during the first.
    let (outcome, _) = run_scene(
        DESK,
        "desk",
        concat!(
            "[conditions]\n",
            "\"asked(mill)\" = [false, true]\n",
            "[choices]\n",
            "desk = [\"ask_mill\", \"bye\"]\n",
        ),
    );
    assert_ne!(outcome, RunOutcome::Completed);
}

#[test]
fn a_list_of_choice_numbers_picks_by_position_each_time() {
    let (outcome, observations) = run(concat!(
        "[conditions]\n",
        "\"greeted()\" = true\n",
        "[choices]\n",
        "menu = [2, 3]\n",
    ));
    assert_eq!(outcome, RunOutcome::Completed);
    assert_eq!(selected(&observations), ["ask_orla", "leave"]);
}

#[test]
fn an_answer_of_the_wrong_kind_says_what_was_expected() {
    let error = RuntimeFixture::parse(
        Path::new("fixtures/hub.toml"),
        "[conditions]\n\"greeted()\" = \"yes\"\n",
    )
    .expect_err("a string is not a condition answer");
    assert!(
        error
            .to_string()
            .contains("an answer, or a list of answers"),
        "{error}"
    );
}
