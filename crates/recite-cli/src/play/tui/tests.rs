use crate::i18n::{Messages, UiLocale};
use crate::play::preview::run_preview;
use crate::play::record::{FixtureFile, Recording, run_play};
use crate::tui::{Keymap, PromptMode, TextBuffer, TuiInteractionState};
use ratatui::{Terminal, backend::TestBackend};
use recite_compiler::compile::{CompileInput, compile_inputs};
use recite_core::compiled::CompiledDialogue;
use recite_runtime::ConditionExpectedType;

use super::TuiPlayUi;
use super::interaction::enum_condition_variant;
use super::preview::condition_prompt;
use super::state::{TuiPrompt, TuiTranscriptKind};

#[test]
fn condition_prompt_uses_expected_type_specific_state() {
    let boolean = condition_prompt(
        ConditionExpectedType::Bool,
        "trusts(mira)".to_owned(),
        Vec::new(),
        false,
        true,
        Keymap::Standard,
    );
    assert_eq!(
        boolean,
        TuiPrompt::Condition {
            query: "trusts(mira)".to_owned(),
            selected: true,
            interaction: TuiInteractionState::new(PromptMode::Insert),
        }
    );

    let enumeration = condition_prompt(
        ConditionExpectedType::Enum,
        "memory_pressure(hazel, music_shop)".to_owned(),
        vec!["low".to_owned(), "high".to_owned()],
        false,
        true,
        Keymap::Vim,
    );
    assert_eq!(
        enumeration,
        TuiPrompt::EnumCondition {
            query: "memory_pressure(hazel, music_shop)".to_owned(),
            variants: vec!["low".to_owned(), "high".to_owned()],
            accepts_other_variants: false,
            interaction: TuiInteractionState::new(PromptMode::Normal),
            input: TextBuffer::default(),
        }
    );
}

#[test]
fn enum_condition_variant_trims_non_empty_input() {
    let messages = Messages::load(&UiLocale::default()).expect("messages");

    assert_eq!(
        enum_condition_variant("  high  ", &messages).expect("variant"),
        "high"
    );
}

#[test]
fn enum_condition_variant_rejects_empty_input() {
    let messages = Messages::load(&UiLocale::default()).expect("messages");

    assert_eq!(
        enum_condition_variant("  ", &messages)
            .expect_err("empty input")
            .to_string(),
        "invalid play input: enter an enum variant"
    );
}

fn asset(source: &str) -> CompiledDialogue {
    let report = compile_inputs(
        vec![CompileInput::new("test.recite", source)],
        crate::fs::compile_options("test.recitec", None).expect("options"),
    )
    .expect("compiles");
    assert!(report.diagnostics.is_empty(), "{:?}", report.diagnostics);
    report.asset.expect("asset").dialogue
}

#[test]
fn tui_shared_preview_loop_projects_real_events_and_unavailable_focus() {
    let asset = asset(concat!(
        ":: start default\n",
        "> @intro\n",
        "  Choose.\n",
        "  ? requires=(trusts(player)) @locked\n",
        "    Locked.\n",
        "    -> locked\n",
        "  ? @go\n",
        "    Go.\n",
        "    -> branch\n",
        ":: branch\n",
        ":if trusts(player)\n",
        "  ! deferred save(slot)\n",
        "  > @done\n",
        "    Done.\n",
        ":else\n",
        "  ! deferred denied(slot)\n",
        "  > @denied\n",
        "    Denied.\n",
        "-> END\n",
        ":: locked\n",
        "> @locked_line\n",
        "  Locked.\n",
        "-> END\n",
    ));
    let messages = Messages::load(&UiLocale::default()).expect("messages");
    let backend = TestBackend::new(100, 30);
    let mut terminal = Terminal::new(backend).expect("test terminal");
    let intents = [
        crate::tui::TuiIntent::MovePrevious,
        crate::tui::TuiIntent::Submit,
        crate::tui::TuiIntent::Submit,
        crate::tui::TuiIntent::Submit,
        crate::tui::TuiIntent::Submit,
    ];
    let mut ui = TuiPlayUi::new(
        &mut terminal,
        crate::tui::TuiSettings::default(),
        &messages,
        intents,
    );
    run_preview(&asset, "start", None, &mut ui).expect("shared preview loop");

    assert!(ui.state.transcript.iter().any(|entry| {
        entry.kind == TuiTranscriptKind::Choice && entry.id.as_deref() == Some("go")
    }));
    assert_eq!(ui.condition_values.get("trusts(player)"), Some(&false));
    assert!(
        ui.state
            .transcript
            .iter()
            .any(|entry| entry.kind == TuiTranscriptKind::Line && entry.text == "Denied.")
    );
    let kinds = ui
        .state
        .transcript
        .iter()
        .map(|entry| entry.kind)
        .collect::<Vec<_>>();
    assert_eq!(
        kinds,
        [
            TuiTranscriptKind::Condition,
            TuiTranscriptKind::Prompt,
            TuiTranscriptKind::Choice,
            TuiTranscriptKind::Condition,
            TuiTranscriptKind::Line,
            TuiTranscriptKind::End,
            TuiTranscriptKind::Deferred,
            TuiTranscriptKind::Deferred,
        ]
    );
    assert_eq!(ui.state.deferred_queue.len(), 1);
}

#[test]
fn r_on_the_finished_screen_plays_the_scene_again() {
    let asset = asset(concat!(
        ":: start default\n",
        "> @intro\n",
        "  Choose.\n",
        "  ? @stay\n",
        "    Stay.\n",
        "    -> END\n",
        "  ? @leave\n",
        "    Leave.\n",
        "    -> END\n",
    ));
    let messages = Messages::load(&UiLocale::default()).expect("messages");
    let mut terminal = Terminal::new(TestBackend::new(80, 24)).expect("test terminal");
    let intents = [
        crate::tui::TuiIntent::Submit,
        crate::tui::TuiIntent::Restart,
        crate::tui::TuiIntent::MoveNext,
        crate::tui::TuiIntent::Submit,
        crate::tui::TuiIntent::Submit,
    ];
    let mut ui = TuiPlayUi::new(
        &mut terminal,
        crate::tui::TuiSettings::default(),
        &messages,
        intents,
    );
    run_preview(&asset, "start", None, &mut ui).expect("play again, then quit");

    // The second play-through replaced the first.
    let choices = ui
        .state
        .transcript
        .iter()
        .filter(|entry| entry.kind == TuiTranscriptKind::Choice)
        .filter_map(|entry| entry.id.as_deref())
        .collect::<Vec<_>>();
    assert_eq!(choices, ["leave"]);
    assert!(matches!(ui.state.prompt, TuiPrompt::Finished { .. }));
}

#[test]
fn a_replayed_choice_shows_its_prompt_before_the_player_is_asked() {
    let asset = asset(concat!(
        ":: start default\n",
        "> @intro\n",
        "  Choose.\n",
        "  ? @stay\n",
        "    Stay.\n",
        "    -> start\n",
        "  ? @leave\n",
        "    Leave.\n",
        "    -> END\n",
    ));
    let messages = Messages::load(&UiLocale::default()).expect("messages");
    let folder = tempfile::tempdir().expect("tempdir");
    let path = folder.path().join("start.toml");
    std::fs::write(&path, "[dialogue]\nchoices = [\"stay\"]\n").expect("fixture");
    let file = FixtureFile::open(path.clone()).expect("fixture");
    let mut recording = Recording::new(&file, None, &asset);
    let mut terminal = Terminal::new(TestBackend::new(80, 24)).expect("test terminal");
    let intents = [
        crate::tui::TuiIntent::MoveNext,
        crate::tui::TuiIntent::Submit,
        crate::tui::TuiIntent::Submit,
    ];
    let mut ui = TuiPlayUi::new(
        &mut terminal,
        crate::tui::TuiSettings::default(),
        &messages,
        intents,
    );
    run_play(&asset, "start", None, Some(&mut recording), &mut ui).expect("recorded play");

    let shown = ui
        .state
        .transcript
        .iter()
        .map(|entry| (entry.kind, entry.text.as_str()))
        .collect::<Vec<_>>();
    assert_eq!(
        shown,
        [
            (TuiTranscriptKind::Prompt, "Choose."),
            (TuiTranscriptKind::Choice, "Stay."),
            (TuiTranscriptKind::Prompt, "Choose."),
            (TuiTranscriptKind::Choice, "Leave."),
            (TuiTranscriptKind::End, ""),
        ]
    );
    assert_eq!(
        std::fs::read_to_string(&path).expect("fixture"),
        "[dialogue]\nchoices = [\"stay\", \"leave\"]\n"
    );
}
