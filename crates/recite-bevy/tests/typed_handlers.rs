//! Conversations whose effects and conditions go to typed handlers.

use bevy_app::App;
use bevy_asset::{AssetPlugin, Assets, Handle};
use bevy_ecs::entity::Entity;
use bevy_ecs::message::{Message, Messages};
use bevy_ecs::resource::Resource;
use bevy_ecs::system::{Commands, In, ResMut};
use recite_bevy::{
    ReciteAck, ReciteAppExt, ReciteArgumentError, ReciteCondition, ReciteConditionCall,
    ReciteDialogueAsset, ReciteEffect, ReciteEffectCall, ReciteEffectFailed, ReciteEffectProblem,
    ReciteOutput, ReciteOutputValue, RecitePlugin, ReciteRequest, ReciteRestore, ReciteSession,
    ReciteSessionOutput, ReciteSessionRequest, ReciteSymbols, ReciteUnhandledCall, unhandled_calls,
};
use recite_compiler::compile::{CompileInput, CompileOptions, compile_inputs};
use recite_core::EffectId;
use recite_core::compiled::{CompiledAssetId, CompilerVersion, SchemaFingerprint, SourceMapId};
use recite_runtime::{DialogueEvent, EffectAck};

#[path = "typed_handlers/scrollback.rs"]
mod scrollback;

const SHOP: &str = concat!(
    ":: start default\n",
    "! immediate chime()\n",
    "! deferred give(\"receipt\", 1)\n",
    "! blocking give(\"lamp\", 2)\n",
    "> @done\n",
    "  All yours.\n",
    "-> END\n",
);

const NOTHING: [&str; 0] = [];

#[derive(ReciteEffect)]
#[recite(immediate)]
struct Chime;

#[derive(ReciteEffect)]
#[recite(blocking, deferred)]
struct Give {
    item: String,
    count: i64,
}

#[derive(ReciteSymbols, Clone, Copy)]
enum Mood {
    Calm,
    Tense,
}

#[derive(ReciteCondition)]
#[recite(returns = Mood)]
struct MoodOf {
    who: String,
}

#[derive(ReciteCondition)]
struct Owns {
    item: String,
}

/// What the handlers did, in order.
#[derive(Resource, Default)]
struct Log(Vec<String>);

/// Acknowledgements the game is holding on to.
#[derive(Resource, Default)]
struct Held(Vec<ReciteAck>);

fn chime(_: In<ReciteEffectCall<Chime>>, mut log: ResMut<Log>) {
    log.0.push("chime".to_owned());
}

fn give(In(call): In<ReciteEffectCall<Give>>, mut log: ResMut<Log>, mut commands: Commands) {
    let Give { item, count } = call.effect;
    log.0.push(format!("{item} x{count}"));
    call.ack.complete(&mut commands);
}

fn hold(In(call): In<ReciteEffectCall<Give>>, mut held: ResMut<Held>) {
    held.0.push(call.ack);
}

fn app() -> App {
    let mut app = App::new();
    app.add_plugins((AssetPlugin::default(), RecitePlugin));
    app.init_resource::<Log>().init_resource::<Held>();
    app
}

fn compiled(source: &str) -> ReciteDialogueAsset {
    let options = CompileOptions::new(
        CompilerVersion::new("0.1.0").expect("version"),
        CompiledAssetId::new("dialogue/shop.recitec").expect("asset ID"),
        SourceMapId::new("shop-source-map").expect("source map ID"),
        SchemaFingerprint::NoSchema,
    );
    let report =
        compile_inputs([CompileInput::new("shop.recite", source)], options).expect("compiles");
    assert!(report.diagnostics.is_empty(), "{:?}", report.diagnostics);
    let compiled = report.asset.expect("asset").dialogue;
    let bytes = recite_core::compiled::encode_compiled_dialogue(&compiled).expect("flat bytes");
    let loaded = recite_adapter::LoadedDialogue::from_vec(bytes).expect("validates");
    ReciteDialogueAsset::from_loaded(loaded).expect("loads")
}

fn load(app: &mut App, source: &str) -> Handle<ReciteDialogueAsset> {
    let handle = app
        .world_mut()
        .resource_mut::<Assets<ReciteDialogueAsset>>()
        .add(compiled(source));
    app.update();
    handle
}

fn write<M: Message>(app: &mut App, message: M) {
    app.world_mut().resource_mut::<Messages<M>>().write(message);
}

/// The lines spoken and errors reported since the last call.
fn heard(app: &mut App) -> Vec<String> {
    let outputs = app
        .world_mut()
        .resource_mut::<Messages<ReciteOutput>>()
        .drain()
        .collect::<Vec<_>>();
    outputs
        .iter()
        .flat_map(|output| spoken(&output.value))
        .collect()
}

fn spoken(value: &ReciteOutputValue) -> Vec<String> {
    match value {
        ReciteOutputValue::Dialogue(events) | ReciteOutputValue::Resumed { events, .. } => events
            .iter()
            .filter_map(|event| match event {
                DialogueEvent::Line(line) => Some(line.text.clone()),
                _ => None,
            })
            .collect(),
        ReciteOutputValue::Error { error, .. } => vec![format!("error: {error}")],
        _ => Vec::new(),
    }
}

fn frames(app: &mut App) {
    for _ in 0..2 {
        app.update();
    }
}

fn complete(app: &mut App, ack: ReciteAck) {
    ack.complete(&mut app.world_mut().commands());
    app.world_mut().flush();
}

#[test]
fn effects_reach_their_handlers_and_completing_one_continues_the_conversation() {
    let mut app = app();
    app.add_recite_effect(chime).add_recite_effect(give);
    let handle = load(&mut app, SHOP);
    write(&mut app, ReciteRequest::start(handle));
    app.update();
    assert_eq!(app.world().resource::<Log>().0, ["chime", "lamp x2"]);
    app.update();
    assert_eq!(heard(&mut app), ["All yours."]);
    assert_eq!(
        app.world().resource::<Log>().0,
        ["chime", "lamp x2", "receipt x1"]
    );
}

#[test]
fn an_effect_can_be_held_until_the_game_is_ready() {
    let mut app = app();
    app.add_recite_effect(chime).add_recite_effect(hold);
    let handle = load(&mut app, SHOP);
    write(&mut app, ReciteRequest::start(handle));
    frames(&mut app);
    assert_eq!(heard(&mut app), NOTHING);
    let ack = app.world_mut().resource_mut::<Held>().0.remove(0);
    complete(&mut app, ack);
    app.update();
    assert_eq!(heard(&mut app), ["All yours."]);
}

#[test]
fn an_acknowledgement_from_an_earlier_run_does_nothing() {
    let mut app = app();
    app.add_recite_effect(chime).add_recite_effect(hold);
    let handle = load(&mut app, SHOP);
    write(&mut app, ReciteRequest::start(handle.clone()));
    app.update();
    // Both runs of the conversation are in the same frame, so their outputs are read together.
    write(&mut app, ReciteRequest::End);
    write(&mut app, ReciteRequest::start(handle));
    frames(&mut app);
    let mut held = std::mem::take(&mut app.world_mut().resource_mut::<Held>().0);
    assert_eq!(held.len(), 2);
    let current = held.remove(1);
    let earlier = held.remove(0);

    complete(&mut app, earlier);
    frames(&mut app);
    assert!(
        heard(&mut app).is_empty(),
        "the second run is still waiting"
    );
    complete(&mut app, current);
    app.update();
    assert_eq!(heard(&mut app), ["All yours."]);
}

#[test]
fn each_session_has_its_own_acknowledgement() {
    let mut app = app();
    app.add_recite_effect(chime).add_recite_effect(hold);
    let handle = load(&mut app, SHOP);
    let sessions: [Entity; 2] =
        std::array::from_fn(|_| app.world_mut().spawn(ReciteSession::default()).id());
    for session in sessions {
        let request = ReciteRequest::start(handle.clone());
        write(&mut app, ReciteSessionRequest::new(session, request));
    }
    frames(&mut app);
    let held = std::mem::take(&mut app.world_mut().resource_mut::<Held>().0);
    let [_, second] = <[_; 2]>::try_from(held).expect("one from each session");
    app.world_mut()
        .resource_mut::<Messages<ReciteSessionOutput>>()
        .clear();
    complete(&mut app, second);
    app.update();
    let outputs = app
        .world_mut()
        .resource_mut::<Messages<ReciteSessionOutput>>()
        .drain()
        .map(|output| (output.session, spoken(&output.value)))
        .collect::<Vec<_>>();
    assert_eq!(outputs, [(sessions[1], vec!["All yours.".to_owned()])]);
}

#[test]
fn a_restored_save_asks_for_its_blocking_effect_again() {
    let mut app = app();
    app.add_recite_effect(chime).add_recite_effect(hold);
    let handle = load(&mut app, SHOP);
    write(&mut app, ReciteRequest::start(handle.clone()));
    write(&mut app, ReciteRequest::Snapshot);
    app.update();
    let saved = app
        .world_mut()
        .resource_mut::<Messages<ReciteOutput>>()
        .drain()
        .find_map(|output| match output.value {
            ReciteOutputValue::Snapshot(bytes) => Some(bytes),
            _ => None,
        })
        .expect("a save");
    write(&mut app, ReciteRequest::End);
    write(
        &mut app,
        ReciteRequest::Restore(ReciteRestore::new(handle, saved)),
    );
    frames(&mut app);
    heard(&mut app);
    let restored = app
        .world_mut()
        .resource_mut::<Held>()
        .0
        .pop()
        .expect("asked again");
    complete(&mut app, restored);
    app.update();
    assert_eq!(heard(&mut app), ["All yours."]);
}

#[test]
fn an_effect_nothing_can_carry_out_is_failed_and_reported() {
    let mut app = app();
    app.add_recite_effect(chime);
    let handle = load(&mut app, SHOP);
    write(&mut app, ReciteRequest::start(handle));
    frames(&mut app);
    assert_eq!(heard(&mut app), ["All yours."]);
    let failed = app
        .world_mut()
        .resource_mut::<Messages<ReciteEffectFailed>>()
        .drain()
        .map(|failed| (failed.request.function, failed.problem))
        .collect::<Vec<_>>();
    let unhandled = || ("give".to_owned(), ReciteEffectProblem::Unhandled);
    assert_eq!(failed, [unhandled(), unhandled()]);
}

#[test]
fn a_handler_bevy_cannot_run_does_not_hold_the_conversation() {
    let mut app = app();
    app.add_recite_effect(chime).add_recite_effect(give);
    let handle = load(&mut app, SHOP);
    app.world_mut().remove_resource::<Log>();
    write(&mut app, ReciteRequest::start(handle));
    frames(&mut app);
    assert_eq!(heard(&mut app), ["All yours."]);
    let failed = app.world().resource::<Messages<ReciteEffectFailed>>();
    assert!(!failed.is_empty());
}

#[test]
fn an_effect_left_to_the_output_waits_for_the_game() {
    let mut app = app();
    app.add_recite_effect(chime).leave_recite_effect("give");
    let handle = load(&mut app, SHOP);
    write(&mut app, ReciteRequest::start(handle));
    frames(&mut app);
    assert_eq!(heard(&mut app), NOTHING);
    assert!(
        app.world()
            .resource::<Messages<ReciteEffectFailed>>()
            .is_empty()
    );
}

#[test]
fn a_game_without_typed_effects_is_unchanged() {
    let mut app = app();
    let handle = load(&mut app, SHOP);
    write(&mut app, ReciteRequest::start(handle));
    app.update();
    let effect = app
        .world_mut()
        .resource_mut::<Messages<ReciteOutput>>()
        .drain()
        .find_map(|output| match output.value {
            ReciteOutputValue::Dialogue(events) => events.into_iter().find_map(blocking),
            _ => None,
        })
        .expect("a blocking effect");
    app.update();
    assert_eq!(heard(&mut app), NOTHING);
    let ack = EffectAck::Completed;
    write(&mut app, ReciteRequest::AcknowledgeEffect { effect, ack });
    app.update();
    assert_eq!(heard(&mut app), ["All yours."]);
}

fn blocking(event: DialogueEvent) -> Option<EffectId> {
    match event {
        DialogueEvent::Effect(effect) if effect.function == "give" => Some(effect.id),
        _ => None,
    }
}

const GATE: &str = concat!(
    ":: start default\n",
    ":match mood_of(guard)\n",
    "  :case calm\n",
    "    > @calm\n",
    "      Evening.\n",
    "  :case tense\n",
    "    > @tense\n",
    "      Halt!\n",
    ":if owns(\"pass\") and not owns(\"sword\")\n",
    "  > @through\n",
    "    Go on through.\n",
    "-> END\n",
);

#[test]
fn conditions_answer_with_rust_values() {
    let mut app = app();
    app.add_recite_condition(|call: &ReciteConditionCall<MoodOf>| {
        if call.condition.who == "guard" {
            Mood::Tense
        } else {
            Mood::Calm
        }
    })
    .add_recite_condition(|call: &ReciteConditionCall<Owns>| {
        call.session.is_none() && call.condition.item == "pass"
    });
    let handle = load(&mut app, GATE);
    write(&mut app, ReciteRequest::start(handle));
    app.update();
    assert_eq!(heard(&mut app), ["Halt!", "Go on through."]);
}

#[test]
fn a_loaded_asset_lists_every_call_the_game_cannot_handle_once() {
    let mut app = app();
    app.add_recite_effect(give)
        .add_recite_condition(|_: &ReciteConditionCall<Owns>| true);
    let asset = compiled(concat!(
        ":: start default\n",
        "! immediate chime()\n",
        "! immediate chime()\n",
        "! blocking give(\"lamp\")\n",
        "! deferred give(\"lamp\", 1)\n",
        ":if owns(3) or rich()\n",
        "  > @rich\n",
        "    Sir.\n",
        "-> END\n",
    ));
    let unhandled = unhandled_calls(app.world(), &asset);
    assert_eq!(
        unhandled[1],
        ReciteUnhandledCall::Effect {
            name: "give".to_owned(),
            arguments: Some(ReciteArgumentError::Count {
                expected: 2,
                found: 1
            }),
        }
    );
    let shown = unhandled
        .iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>();
    assert_eq!(
        shown,
        [
            "effect `chime` has no handler",
            "effect `give`: expected 2 arguments, found 1",
            "condition `owns`: argument `item` can't be Integer(3)",
            "condition `rich` has no handler",
        ]
    );
}

#[cfg(debug_assertions)]
#[test]
fn an_effect_held_through_a_reload_can_still_be_completed() {
    let mut app = app();
    app.add_recite_effect(chime).add_recite_effect(hold);
    let handle = load(&mut app, SHOP);
    write(&mut app, ReciteRequest::start(handle.clone()));
    app.update();
    let edited = compiled(&SHOP.replace("All yours.", "Mind how you go."));
    app.world_mut()
        .resource_mut::<Assets<ReciteDialogueAsset>>()
        .insert(handle.id(), edited)
        .expect("replaces the asset");
    frames(&mut app);
    let held = std::mem::take(&mut app.world_mut().resource_mut::<Held>().0);
    let [ack] = <[_; 1]>::try_from(held).expect("asked once");
    complete(&mut app, ack);
    app.update();
    assert_eq!(heard(&mut app), ["Mind how you go."]);
}

#[test]
#[should_panic(expected = "the effect `give` already has a handler")]
fn an_effect_has_one_handler() {
    app().add_recite_effect(give).add_recite_effect(hold);
}
