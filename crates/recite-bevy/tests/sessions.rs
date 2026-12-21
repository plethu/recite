//! Sessions on their own entities, running at once and alongside the resource-owned session.

use std::sync::{Arc, Mutex};

use bevy_app::{App, Update};
use bevy_asset::{AssetPlugin, Assets, Handle};
use bevy_ecs::change_detection::DetectChanges;
use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::hierarchy::ChildOf;
use bevy_ecs::message::{Message, Messages};
use bevy_ecs::system::Commands;
use bevy_ecs::world::Ref;
use recite_bevy::{
    ReciteConditions, ReciteDialogueAsset, ReciteInterpolation, ReciteOutput, ReciteOutputValue,
    ReciteOwner, RecitePlugin, ReciteRequest, ReciteRestore, ReciteSession,
    ReciteSessionInterpolation, ReciteSessionMissing, ReciteSessionOutput, ReciteSessionRequest,
};
use recite_compiler::compile::{CompileInput, CompileOptions, compile_inputs};
use recite_core::{
    EffectId, ScalarValue,
    compiled::{CompiledAssetId, CompilerVersion, SchemaFingerprint, SourceMapId},
};
use recite_runtime::{ConditionValue, DialogueEvent, EffectAck};

/// A line, then an effect that holds the scene until the game acknowledges it.
const BARK: &str = concat!(
    ":: start default\n",
    "> @hail\n",
    "  Mind the step.\n",
    "! blocking wave()\n",
    "> @bye\n",
    "  Off you go.\n",
    "-> END\n",
);
const CHOICE: &str = concat!(
    ":: start default\n",
    "> @ask\n",
    "  Well?\n",
    "? requires=(friendly()) @yes\n",
    "  Yes.\n",
    "  -> END\n",
);

fn app(source: &str) -> (App, Handle<ReciteDialogueAsset>) {
    let mut app = App::new();
    app.add_plugins((AssetPlugin::default(), RecitePlugin));
    let handle = app
        .world_mut()
        .resource_mut::<Assets<ReciteDialogueAsset>>()
        .add(compiled(source));
    app.update();
    (app, handle)
}

fn compiled(source: &str) -> ReciteDialogueAsset {
    let options = CompileOptions::new(
        CompilerVersion::new("0.1.0").expect("version"),
        CompiledAssetId::new("dialogue/bark.recitec").expect("asset ID"),
        SourceMapId::new("bark-source-map").expect("source map ID"),
        SchemaFingerprint::NoSchema,
    );
    let report =
        compile_inputs([CompileInput::new("bark.recite", source)], options).expect("compiles");
    assert!(report.diagnostics.is_empty(), "{:?}", report.diagnostics);
    ReciteDialogueAsset::from_bytes(&report.asset.expect("asset").messagepack).expect("loads")
}

fn write<M: Message>(app: &mut App, message: M) {
    app.world_mut().resource_mut::<Messages<M>>().write(message);
}

fn drain<M: Message>(app: &mut App) -> Vec<M> {
    app.world_mut()
        .resource_mut::<Messages<M>>()
        .drain()
        .collect()
}

fn spawn_session(app: &mut App) -> Entity {
    app.world_mut().spawn(ReciteSession::default()).id()
}

/// Sends one request to a session and returns the one output it gives.
fn send(app: &mut App, session: Entity, request: ReciteRequest) -> ReciteSessionOutput {
    write(app, ReciteSessionRequest::new(session, request));
    app.update();
    let [output] = <[_; 1]>::try_from(drain::<ReciteSessionOutput>(app)).expect("one output");
    assert_eq!(output.session, session);
    output
}

fn events(value: &ReciteOutputValue) -> &[DialogueEvent] {
    match value {
        ReciteOutputValue::Dialogue(events) | ReciteOutputValue::Resumed { events, .. } => events,
        other => panic!("expected dialogue, got {other:?}"),
    }
}

fn lines(value: &ReciteOutputValue) -> Vec<&str> {
    events(value)
        .iter()
        .filter_map(|event| match event {
            DialogueEvent::Line(line) => Some(line.text.as_str()),
            _ => None,
        })
        .collect()
}

fn pending_effect(value: &ReciteOutputValue) -> EffectId {
    events(value)
        .iter()
        .find_map(|event| match event {
            DialogueEvent::Effect(effect) => Some(effect.id.clone()),
            _ => None,
        })
        .expect("a pending effect")
}

fn completed(effect: EffectId) -> ReciteRequest {
    ReciteRequest::AcknowledgeEffect {
        effect,
        ack: EffectAck::Completed,
    }
}

#[test]
fn acknowledging_an_effect_advances_only_the_session_named() {
    let (mut app, handle) = app(BARK);
    let first = spawn_session(&mut app);
    let second = spawn_session(&mut app);
    write(&mut app, ReciteRequest::start(handle.clone()));
    app.update();
    let owned = pending_effect(&drain::<ReciteOutput>(&mut app)[0].value);
    let started = send(&mut app, first, ReciteRequest::start(handle.clone()));
    let effect = pending_effect(&started.value);
    let other = send(&mut app, second, ReciteRequest::start(handle));
    // Only the entity tells the sessions apart.
    assert_eq!(pending_effect(&other.value), effect);
    assert_eq!(owned, effect);

    let advanced = send(&mut app, first, completed(effect.clone()));

    assert_eq!(lines(&advanced.value), ["Off you go."]);
    assert_eq!((started.sequence.get(), advanced.sequence.get()), (0, 1));
    assert!(drain::<ReciteOutput>(&mut app).is_empty());
    // The other two still wait on their own effect.
    let other = send(&mut app, second, completed(effect.clone()));
    assert_eq!(lines(&other.value), ["Off you go."]);
    assert_eq!(other.sequence.get(), 1);
    write(&mut app, completed(effect));
    app.update();
    assert_eq!(
        lines(&drain::<ReciteOutput>(&mut app)[0].value),
        ["Off you go."]
    );
}

#[test]
fn the_owner_goes_first_then_sessions_in_the_order_they_were_asked() {
    let (mut app, handle) = app(CHOICE);
    let asked = Arc::new(Mutex::new(Vec::new()));
    let seen = Arc::clone(&asked);
    app.world_mut()
        .resource_mut::<ReciteConditions>()
        .register_with_session("friendly", move |_, session, _| {
            seen.lock().expect("order").push(session);
            Ok(ConditionValue::Bool(true))
        });
    let first = spawn_session(&mut app);
    let second = spawn_session(&mut app);

    for session in [second, first] {
        let start = ReciteRequest::start(handle.clone());
        write(&mut app, ReciteSessionRequest::new(session, start));
    }
    write(&mut app, ReciteRequest::start(handle));
    write(
        &mut app,
        ReciteSessionRequest::new(second, ReciteRequest::RecheckPrompt),
    );
    app.update();

    assert_eq!(
        *asked.lock().expect("order"),
        [None, Some(second), Some(first), Some(second)]
    );
    let outputs = drain::<ReciteSessionOutput>(&mut app)
        .into_iter()
        .map(|output| (output.session, output.sequence.get()))
        .collect::<Vec<_>>();
    assert_eq!(outputs, [(second, 0), (first, 0), (second, 1)]);
}

#[test]
fn sessions_survive_a_condition_that_panics() {
    let (mut app, handle) = app(CHOICE);
    app.set_error_handler(bevy_ecs::error::warn);
    app.world_mut()
        .resource_mut::<ReciteConditions>()
        .register("friendly", |_, _| Ok(ConditionValue::Bool(true)));
    let session = spawn_session(&mut app);
    send(&mut app, session, ReciteRequest::start(handle.clone()));
    write(&mut app, ReciteRequest::start(handle));
    app.update();

    app.world_mut()
        .resource_mut::<ReciteConditions>()
        .register("friendly", |_, _| panic!("the game's own bug"));
    let recheck = ReciteSessionRequest::new(session, ReciteRequest::RecheckPrompt);
    write(&mut app, recheck);
    app.update();
    write(&mut app, ReciteRequest::RecheckPrompt);
    app.update();

    let owner = app.world().resource::<ReciteOwner>();
    assert!(owner.has_active_session());
    let saved = send(&mut app, session, ReciteRequest::Snapshot);
    assert!(matches!(saved.value, ReciteOutputValue::Snapshot(_)));
    assert_eq!(saved.sequence.get(), 1);
}

#[test]
fn a_condition_can_answer_for_the_speaker_who_asks() {
    #[derive(Component)]
    struct Friendly(bool);

    let (mut app, handle) = app(CHOICE);
    app.world_mut()
        .resource_mut::<ReciteConditions>()
        .register_with_session("friendly", |world, session, _| {
            let friendly = session
                .and_then(|session| world.get::<ChildOf>(session))
                .and_then(|child| world.get::<Friendly>(child.parent()))
                .is_some_and(|friendly| friendly.0);
            Ok(ConditionValue::Bool(friendly))
        });

    for friendly in [true, false] {
        let speaker = app.world_mut().spawn(Friendly(friendly)).id();
        let session = app
            .world_mut()
            .spawn((ReciteSession::default(), ChildOf(speaker)))
            .id();
        let started = send(&mut app, session, ReciteRequest::start(handle.clone()));
        let available = events(&started.value).iter().find_map(|event| match event {
            DialogueEvent::Prompt { choices, .. } => Some(choices[0].availability.is_available()),
            _ => None,
        });
        assert_eq!(available, Some(friendly));
    }
}

#[test]
fn a_session_uses_its_own_values_before_the_shared_ones() {
    let (mut app, handle) = app(concat!(
        ":: start default\n",
        "> bind=(npc:string=$npc) bind=(player:string=$player) @hail\n",
        "  {npc} waves at {player}.\n",
        "-> END\n",
    ));
    let text = |value: &str| ScalarValue::String(value.to_owned());
    let mut shared = ReciteInterpolation::default();
    shared.0.insert("npc".to_owned(), text("Someone"));
    shared.0.insert("player".to_owned(), text("Mari"));
    app.insert_resource(shared);
    let mut own = ReciteSessionInterpolation::default();
    own.0.insert("npc".to_owned(), text("Orla"));
    let named = app.world_mut().spawn((ReciteSession::default(), own)).id();
    let unnamed = spawn_session(&mut app);

    let named = send(&mut app, named, ReciteRequest::start(handle.clone()));
    assert_eq!(lines(&named.value), ["Orla waves at Mari."]);
    let unnamed = send(&mut app, unnamed, ReciteRequest::start(handle));
    assert_eq!(lines(&unnamed.value), ["Someone waves at Mari."]);
}

#[test]
fn a_session_despawns_with_its_speaker_and_later_requests_come_back() {
    let (mut app, handle) = app(BARK);
    let speaker = app.world_mut().spawn_empty().id();
    let session = app
        .world_mut()
        .spawn((ReciteSession::default(), ChildOf(speaker)))
        .id();
    let started = send(&mut app, session, ReciteRequest::start(handle.clone()));
    let effect = pending_effect(&started.value);
    app.world_mut().despawn(speaker);
    let bystander = app.world_mut().spawn_empty().id();

    write(
        &mut app,
        ReciteSessionRequest::new(session, completed(effect.clone())),
    );
    write(
        &mut app,
        ReciteSessionRequest::new(bystander, ReciteRequest::start(handle)),
    );
    app.update();

    assert!(drain::<ReciteSessionOutput>(&mut app).is_empty());
    let missing = drain::<ReciteSessionMissing>(&mut app);
    assert_eq!(
        missing.iter().map(|m| m.session).collect::<Vec<_>>(),
        [session, bystander]
    );
    assert!(matches!(
        &missing[0].request,
        ReciteRequest::AcknowledgeEffect { effect: returned, .. } if *returned == effect
    ));
}

#[test]
fn saved_sessions_resume_on_newly_spawned_entities() {
    let (mut app, handle) = app(concat!(
        ":: start default\n",
        "! blocking wave()\n",
        "> @hail\n",
        "  Mind the step.\n",
        "! blocking wave()\n",
        "> @bye\n",
        "  Off you go.\n",
        "-> END\n",
    ));
    let sessions = [spawn_session(&mut app), spawn_session(&mut app)];
    let mut query = app.world_mut().query::<&ReciteSession>();
    let idle = query.get(app.world(), sessions[0]).expect("session");
    assert!(idle.snapshot().is_err(), "nothing to save before a start");
    let [_, ahead] = sessions.map(|session| {
        let started = send(&mut app, session, ReciteRequest::start(handle.clone()));
        pending_effect(&started.value)
    });
    send(&mut app, sessions[1], completed(ahead));

    let saves = sessions.map(|session| {
        let session = query.get(app.world(), session).expect("session");
        session.snapshot().expect("snapshot")
    });
    let requested = send(&mut app, sessions[0], ReciteRequest::Snapshot);
    assert!(matches!(requested.value, ReciteOutputValue::Snapshot(bytes) if bytes == saves[0]));
    for session in sessions {
        app.world_mut().despawn(session);
    }

    for (save, expected) in saves.into_iter().zip(["Mind the step.", "Off you go."]) {
        let session = spawn_session(&mut app);
        let restore = ReciteRestore::new(handle.clone(), save);
        let restored = send(&mut app, session, ReciteRequest::Restore(restore));
        let resumed = send(
            &mut app,
            session,
            completed(pending_effect(&restored.value)),
        );
        assert_eq!(lines(&resumed.value), [expected]);
    }
}

#[test]
fn a_session_spawned_and_started_by_commands_needs_no_ordering() {
    let (mut app, handle) = app(BARK);
    let mut start = Some(ReciteRequest::start(handle));
    app.add_systems(Update, move |mut commands: Commands| {
        if let Some(start) = start.take() {
            let session = commands.spawn(ReciteSession::default()).id();
            commands.write_message(ReciteSessionRequest::new(session, start));
        }
    });
    app.update();
    app.update();

    assert!(drain::<ReciteSessionMissing>(&mut app).is_empty());
    let outputs = drain::<ReciteSessionOutput>(&mut app);
    assert_eq!(lines(&outputs[0].value), ["Mind the step."]);
}

#[test]
fn a_request_changes_only_the_session_it_names() {
    const SESSIONS: usize = 10;

    let (mut app, handle) = app(BARK);
    let sessions = (0..SESSIONS)
        .map(|_| spawn_session(&mut app))
        .collect::<Vec<_>>();
    for session in &sessions {
        let start = ReciteRequest::start(handle.clone());
        write(&mut app, ReciteSessionRequest::new(*session, start));
    }
    app.update();
    let outputs = drain::<ReciteSessionOutput>(&mut app);
    assert_eq!(outputs.len(), SESSIONS);
    let effect = pending_effect(&outputs[0].value);

    let advance = ReciteSessionRequest::new(sessions[SESSIONS / 2], completed(effect));
    let before = app.world_mut().change_tick();
    write(&mut app, advance);
    app.update();

    let now = app.world_mut().change_tick();
    let mut query = app.world_mut().query::<(Entity, Ref<ReciteSession>)>();
    let touched = query
        .iter(app.world())
        .filter(|(_, session)| session.last_changed().is_newer_than(before, now))
        .map(|(entity, _)| entity)
        .collect::<Vec<_>>();
    assert_eq!(touched, [sessions[SESSIONS / 2]]);
    assert!(!app.world().resource::<ReciteOwner>().has_active_session());
}
