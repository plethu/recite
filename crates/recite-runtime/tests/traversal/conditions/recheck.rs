use recite_runtime::{
    DialogueChoice, recheck_prompt,
    snapshot::{decode_session_messagepack, encode_session_messagepack},
};

use super::*;

const LEVEL_GATE: &str = concat!(
    ":: start default\n",
    "! immediate grant_xp(50)\n",
    "> @gate\n",
    "  The door hums.\n",
    "  ? requires=(level_at_least(2)) @open\n",
    "    Open it.\n",
    "    -> opened\n",
    "  ? @leave\n",
    "    Leave.\n",
    "    -> END\n",
    ":: opened\n",
    "! blocking open_door(vault)\n",
    "-> END\n",
);

fn level(reached: bool) -> RecordingContext {
    RecordingContext::default().with("level_at_least", reached)
}

fn open_is_available(event: &DialogueEvent) -> bool {
    let DialogueEvent::Prompt { choices, .. } = event else {
        panic!("expected a prompt, got {event:?}");
    };
    let open: &DialogueChoice = choices
        .iter()
        .find(|choice| choice.id.as_str() == "open")
        .expect("the prompt offers `open`");
    open.availability.is_available()
}

fn open() -> ChoiceId {
    ChoiceId::new("open").expect("valid choice ID")
}

/// Starts the scene and returns the prompt, which arrives before the game applies the XP.
fn at_gate(asset: &CompiledDialogue) -> (recite_runtime::DialogueSession, DialogueEvent) {
    let mut session = start_scene(asset, None).expect("starts");
    let effect = next_with_context(asset, &mut session, &level(false)).expect("emits the XP");
    assert!(matches!(effect, DialogueEvent::Effect(_)));
    let prompt = next_with_context(asset, &mut session, &level(false)).expect("emits the prompt");
    (session, prompt)
}

#[test]
fn recheck_unlocks_a_choice_after_the_game_changes_state() {
    let asset = compile_asset("dialogue/start.recite", LEVEL_GATE);
    let (mut session, prompt) = at_gate(&asset);
    assert!(!open_is_available(&prompt));

    let rechecked = recheck_prompt(&asset, &mut session, &level(true)).expect("re-checks");

    assert!(open_is_available(&rechecked));
    let DialogueEvent::Prompt { line, .. } = &rechecked else {
        unreachable!("checked above");
    };
    assert_eq!(line.as_ref().map(|line| line.id.as_str()), Some("gate"));
    assert!(matches!(
        choose_with_context(&asset, &mut session, open(), &level(true)),
        Ok(DialogueEvent::Effect(_))
    ));
}

#[test]
fn recheck_locks_a_choice_again() {
    let asset = compile_asset("dialogue/start.recite", LEVEL_GATE);
    let (mut session, _) = at_gate(&asset);
    recheck_prompt(&asset, &mut session, &level(true)).expect("re-checks");

    let rechecked = recheck_prompt(&asset, &mut session, &level(false)).expect("re-checks");

    assert!(!open_is_available(&rechecked));
    assert!(matches!(
        choose_with_context(&asset, &mut session, open(), &level(false)),
        Err(DialogueError::UnavailableChoice { .. })
    ));
}

#[test]
fn recheck_takes_no_traversal_step() {
    let asset = compile_asset("dialogue/start.recite", LEVEL_GATE);
    let (mut plain, _) = at_gate(&asset);
    let (mut rechecked, _) = at_gate(&asset);
    for _ in 0..3 {
        recheck_prompt(&asset, &mut rechecked, &level(true)).expect("re-checks");
    }
    let unlocked = level(true);
    recheck_prompt(&asset, &mut plain, &unlocked).expect("re-checks");

    assert_eq!(
        choose_with_context(&asset, &mut rechecked, open(), &unlocked),
        choose_with_context(&asset, &mut plain, open(), &unlocked),
        "the blocking effect keeps the ID it has without extra re-checks"
    );
}

#[test]
fn recheck_needs_a_waiting_prompt() {
    let asset = compile_asset("dialogue/start.recite", LEVEL_GATE);
    let mut session = start_scene(&asset, None).expect("starts");
    assert_eq!(
        recheck_prompt(&asset, &mut session, &level(true)),
        Err(DialogueError::NoPromptToRecheck)
    );

    let (mut session, _) = at_gate(&asset);
    recheck_prompt(&asset, &mut session, &level(true)).expect("re-checks");
    let DialogueEvent::Effect(effect) =
        choose_with_context(&asset, &mut session, open(), &level(true)).expect("chooses")
    else {
        panic!("expected the blocking effect");
    };
    assert_eq!(
        recheck_prompt(&asset, &mut session, &level(true)),
        Err(DialogueError::EffectPending { effect: effect.id })
    );

    let (mut session, _) = at_gate(&asset);
    let leave = ChoiceId::new("leave").expect("valid choice ID");
    choose_with_context(&asset, &mut session, leave, &level(false)).expect("ends");
    assert_eq!(
        recheck_prompt(&asset, &mut session, &level(true)),
        Err(DialogueError::SessionEnded)
    );
}

#[test]
fn a_save_keeps_the_rechecked_availability() {
    let asset = compile_asset("dialogue/start.recite", LEVEL_GATE);
    let (mut session, _) = at_gate(&asset);
    recheck_prompt(&asset, &mut session, &level(true)).expect("re-checks");

    let bytes = encode_session_messagepack(&asset, &session).expect("saves");
    let mut restored = decode_session_messagepack(&asset, &bytes).expect("restores");

    let presented = next_with_context(&asset, &mut restored, &level(false)).expect("re-presents");
    assert!(open_is_available(&presented));
}
