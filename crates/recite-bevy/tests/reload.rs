//! Running sessions move when their asset is reloaded.

use std::fs;
use std::time::Duration;

use bevy_app::{App, TaskPoolPlugin, Update};
use bevy_asset::{AssetPlugin, AssetServer, Assets, Handle};
use bevy_ecs::change_detection::DetectChanges;
use bevy_ecs::entity::Entity;
use bevy_ecs::message::{Message, Messages};
use bevy_ecs::resource::Resource;
use bevy_ecs::schedule::IntoScheduleConfigs;
use bevy_ecs::system::Res;
use bevy_ecs::world::Ref;
use recite_bevy::{
    AdapterErrorKind, ReciteAssetImport, ReciteAssetStatus, ReciteChoiceAccepted,
    ReciteDialogueAsset, ReciteEffectMessage, ReciteEndingMessage, ReciteErrorMessage,
    ReciteLineMessage, ReciteOutput, ReciteOutputValue, ReciteOwner, RecitePlugin,
    RecitePromptMessage, ReciteRequest, ReciteResumeFallbackMessage, ReciteSession,
    ReciteSessionOutput, ReciteSessionRequest, ReciteSet,
};
use recite_compiler::compile::{CompileInput, CompileOptions, compile_inputs};
use recite_core::{
    ChoiceId,
    compiled::{CompiledAssetId, CompilerVersion, SchemaFingerprint, SourceMapId},
};
use recite_runtime::{
    DialogueEvent,
    resume::{ResumeFallbackReason, ResumeLevel},
};
use tempfile::TempDir;

const SCENE: &str = concat!(
    ":: start default\n",
    "> @ready\n",
    "  It's ready.\n",
    "> @pay\n",
    "  How will you pay?\n",
    "? @cash\n",
    "  Cash.\n",
    "  -> thanks\n",
    ":: thanks\n",
    "> @ta\n",
    "  Ta.\n",
    "-> END\n",
);

fn compiled(source: &str) -> Vec<u8> {
    let options = CompileOptions::new(
        CompilerVersion::new("0.1.0").expect("version"),
        CompiledAssetId::new("dialogue/till.recitec").expect("asset ID"),
        SourceMapId::new("till-source-map").expect("source map ID"),
        SchemaFingerprint::NoSchema,
    );
    let report =
        compile_inputs([CompileInput::new("till.recite", source)], options).expect("compiles");
    assert!(report.diagnostics.is_empty(), "{:?}", report.diagnostics);
    report.asset.expect("asset").messagepack
}

fn asset(source: &str) -> ReciteDialogueAsset {
    ReciteDialogueAsset::from_bytes(&compiled(source)).expect("loads")
}

fn app() -> (App, Handle<ReciteDialogueAsset>) {
    let mut app = App::new();
    app.add_plugins((AssetPlugin::default(), RecitePlugin));
    let handle = app
        .world_mut()
        .resource_mut::<Assets<ReciteDialogueAsset>>()
        .add(asset(SCENE));
    app.update();
    (app, handle)
}

/// Replaces the asset as Bevy's own reload does, then runs until sessions have heard of it.
fn rebuild(app: &mut App, handle: &Handle<ReciteDialogueAsset>, source: &str) {
    app.world_mut()
        .resource_mut::<Assets<ReciteDialogueAsset>>()
        .insert(handle.id(), asset(source))
        .expect("live handle");
    app.update();
    app.update();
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

fn start(app: &mut App, handle: &Handle<ReciteDialogueAsset>) {
    write(app, ReciteRequest::start(handle.clone()));
    app.update();
    drain::<ReciteOutput>(app);
}

fn start_session(app: &mut App, handle: &Handle<ReciteDialogueAsset>) -> Entity {
    let session = app.world_mut().spawn(ReciteSession::default()).id();
    let start = ReciteRequest::start(handle.clone());
    write(app, ReciteSessionRequest::new(session, start));
    app.update();
    drain::<ReciteSessionOutput>(app);
    session
}

fn choose_cash() -> ReciteRequest {
    ReciteRequest::SelectChoice(ChoiceId::new("cash").expect("choice"))
}

fn text(events: &[DialogueEvent]) -> Vec<&str> {
    let mut text = Vec::new();
    for event in events {
        match event {
            DialogueEvent::Line(line) => text.push(line.text.as_str()),
            DialogueEvent::Prompt { line, choices } => {
                text.extend(line.iter().map(|line| line.text.as_str()));
                text.extend(choices.iter().map(|choice| choice.text.as_str()));
            }
            _ => {}
        }
    }
    text
}

#[test]
fn every_running_session_moves_once_and_plays_on() {
    let (mut app, handle) = app();
    start(&mut app, &handle);
    let bark = start_session(&mut app, &handle);

    assert_eq!(drain::<ReciteLineMessage>(&mut app).len(), 4);
    assert_eq!(drain::<RecitePromptMessage>(&mut app).len(), 2);

    let edited = SCENE
        .replace("It's ready.", "All done.")
        .replace("Ta.", "Cheers.");
    rebuild(&mut app, &handle, &edited);

    assert!(drain::<ReciteLineMessage>(&mut app).is_empty());
    assert!(drain::<RecitePromptMessage>(&mut app).is_empty());
    assert!(drain::<ReciteEffectMessage>(&mut app).is_empty());
    assert!(drain::<ReciteEndingMessage>(&mut app).is_empty());
    assert!(drain::<ReciteResumeFallbackMessage>(&mut app).is_empty());
    assert!(drain::<ReciteErrorMessage>(&mut app).is_empty());
    let owner = drain::<ReciteOutput>(&mut app);
    let barks = drain::<ReciteSessionOutput>(&mut app);
    assert_eq!((owner.len(), barks.len()), (1, 1));
    assert_eq!(barks[0].session, bark);
    assert_eq!((owner[0].sequence.get(), barks[0].sequence.get()), (1, 1));
    for value in [&owner[0].value, &barks[0].value] {
        let ReciteOutputValue::Reloaded { report, events } = value else {
            panic!("expected a move, got {value:?}");
        };
        assert_eq!(report.level, ResumeLevel::TextEdited);
        assert_eq!(text(events), ["All done.", "How will you pay?", "Cash."]);
    }
    let current = asset(&edited).revision().clone();
    assert_eq!(
        app.world().resource::<ReciteOwner>().active_revision(),
        Some(&current)
    );

    write(&mut app, choose_cash());
    app.update();
    let [output] = <[_; 1]>::try_from(drain::<ReciteOutput>(&mut app)).expect("one output");
    assert!(
        matches!(output.value, ReciteOutputValue::Dialogue(events) if text(&events) == ["Cheers."])
    );
}

#[test]
fn a_choice_made_in_the_same_frame_applies_to_what_the_player_saw() {
    let (mut app, handle) = app();
    start(&mut app, &handle);
    let edited = SCENE.replace("? @cash\n  Cash.", "? @card\n  Card.");
    app.world_mut()
        .resource_mut::<Assets<ReciteDialogueAsset>>()
        .insert(handle.id(), asset(&edited))
        .expect("live handle");
    app.update();
    assert!(drain::<ReciteOutput>(&mut app).is_empty());

    write(
        &mut app,
        ReciteRequest::SelectChoiceForScrollback(ChoiceId::new("cash").expect("choice")),
    );
    app.update();

    let outputs = drain::<ReciteOutput>(&mut app);
    let [accepted] =
        <[_; 1]>::try_from(drain::<ReciteChoiceAccepted>(&mut app)).expect("one accepted choice");
    assert_eq!(accepted.session, None);
    assert_eq!(accepted.sequence, outputs[0].sequence);
    assert!(
        matches!(&outputs[0].value, ReciteOutputValue::Dialogue(events) if text(events) == ["Ta."])
    );
}

#[test]
fn a_session_whose_place_is_gone_says_so_once_and_plays_on() {
    let (mut app, handle) = app();
    start(&mut app, &handle);

    rebuild(&mut app, &handle, &SCENE.replace(":: start", ":: opening"));
    assert!(drain::<ReciteResumeFallbackMessage>(&mut app).is_empty());
    let [output] = <[_; 1]>::try_from(drain::<ReciteOutput>(&mut app)).expect("one output");
    for _ in 0..3 {
        app.update();
        assert!(drain::<ReciteOutput>(&mut app).is_empty());
    }

    let ReciteOutputValue::ReloadFallback(fallback) = output.value else {
        panic!("expected a fallback, got {:?}", output.value);
    };
    assert_eq!(fallback.reason, ResumeFallbackReason::BlockRemoved);
    write(&mut app, choose_cash());
    app.update();
    let [output] = <[_; 1]>::try_from(drain::<ReciteOutput>(&mut app)).expect("one output");
    assert!(
        matches!(output.value, ReciteOutputValue::Dialogue(events) if text(&events) == ["Ta."])
    );
}

#[test]
fn an_error_names_the_asset_and_the_next_revision_is_tried() {
    let (mut app, handle) = app();
    start(&mut app, &handle);
    let session = start_session(&mut app, &handle);
    let unanswered = SCENE.replace(
        "> @ready\n  It's ready.",
        "> bind=(car:string=$car) @ready\n  The {car} is ready.",
    );
    rebuild(&mut app, &handle, &unanswered);
    let [owner_error, entity_error] =
        <[_; 2]>::try_from(drain::<ReciteErrorMessage>(&mut app)).expect("two reload errors");
    for (message, expected_session) in [(owner_error, None), (entity_error, Some(session))] {
        assert_eq!(message.session, expected_session);
        assert_eq!(message.sequence.get(), 1);
        assert_eq!(message.handle_id, Some(handle.id()));
        assert_eq!(message.error.kind(), AdapterErrorKind::Localisation);
    }
    let [output] = <[_; 1]>::try_from(drain::<ReciteOutput>(&mut app)).expect("one output");
    assert!(matches!(
        output.value,
        ReciteOutputValue::Error { error, handle_id }
            if error.kind() == AdapterErrorKind::Localisation && handle_id == Some(handle.id())
    ));

    rebuild(
        &mut app,
        &handle,
        &SCENE.replace("It's ready.", "All done."),
    );
    let [output] = <[_; 1]>::try_from(drain::<ReciteOutput>(&mut app)).expect("one output");
    assert!(matches!(output.value, ReciteOutputValue::Reloaded { .. }));
}

#[test]
fn only_sessions_on_a_changed_asset_are_touched() {
    let (mut app, handle) = app();
    let other = app
        .world_mut()
        .resource_mut::<Assets<ReciteDialogueAsset>>()
        .add(asset(SCENE));
    app.update();
    let moved = start_session(&mut app, &handle);
    let bystander = start_session(&mut app, &other);
    let idle = app.world_mut().spawn(ReciteSession::default()).id();
    let touched = |app: &mut App, since| {
        let now = app.world_mut().change_tick();
        let mut query = app.world_mut().query::<(Entity, Ref<ReciteSession>)>();
        [moved, bystander, idle].map(|session| {
            query
                .get(app.world(), session)
                .expect("session")
                .1
                .last_changed()
                .is_newer_than(since, now)
        })
    };

    let before = app.world_mut().change_tick();
    rebuild(&mut app, &handle, SCENE);
    assert_eq!(touched(&mut app, before), [false; 3], "nothing changed");

    let before = app.world_mut().change_tick();
    rebuild(&mut app, &handle, &SCENE.replace("Ta.", "Cheers."));
    assert_eq!(touched(&mut app, before), [true, false, false]);
}

#[test]
fn an_edit_made_while_recite_is_paused_arrives_when_it_resumes() {
    #[derive(Resource)]
    struct Paused(bool);

    let (mut app, handle) = app();
    app.insert_resource(Paused(false)).configure_sets(
        Update,
        ReciteSet::ProcessRequests.run_if(|paused: Res<Paused>| !paused.0),
    );
    start(&mut app, &handle);

    app.insert_resource(Paused(true));
    rebuild(
        &mut app,
        &handle,
        &SCENE.replace("It's ready.", "All done."),
    );
    for _ in 0..3 {
        app.update();
    }
    assert!(drain::<ReciteOutput>(&mut app).is_empty());

    app.insert_resource(Paused(false));
    app.update();
    let [output] = <[_; 1]>::try_from(drain::<ReciteOutput>(&mut app)).expect("one output");
    assert!(matches!(output.value, ReciteOutputValue::Reloaded { .. }));
}

#[test]
fn a_rejected_file_leaves_the_session_playing_until_a_good_one_arrives() {
    let temp = TempDir::new().expect("folder");
    let path = temp.path().join("till.recitec");
    fs::write(&path, compiled(SCENE)).expect("writes");
    let mut app = App::new();
    app.add_plugins((
        TaskPoolPlugin::default(),
        AssetPlugin {
            file_path: temp.path().to_string_lossy().into_owned(),
            ..Default::default()
        },
        RecitePlugin,
    ));
    let handle = app
        .world()
        .resource::<AssetServer>()
        .load::<ReciteDialogueAsset>("till.recitec");
    until(&mut app, |import| {
        matches!(import, ReciteAssetImport::Accepted { .. })
    });
    start(&mut app, &handle);

    fs::write(&path, b"half a file").expect("writes");
    app.world().resource::<AssetServer>().reload("till.recitec");
    until(&mut app, |import| {
        matches!(import, ReciteAssetImport::Rejected { .. })
    });
    assert!(drain::<ReciteOutput>(&mut app).is_empty());

    fs::write(&path, compiled(&SCENE.replace("It's ready.", "All done."))).expect("writes");
    app.world().resource::<AssetServer>().reload("till.recitec");
    until(&mut app, |import| {
        matches!(import, ReciteAssetImport::Accepted { .. })
    });
    let outputs = drain::<ReciteOutput>(&mut app);
    assert!(matches!(
        &outputs[..],
        [ReciteOutput { value: ReciteOutputValue::Reloaded { events, .. }, .. }]
            if text(events)[0] == "All done."
    ));
}

/// Runs frames until an import matches.
fn until(app: &mut App, matches: impl Fn(&ReciteAssetImport) -> bool) {
    for _ in 0..2_000 {
        app.update();
        if drain::<ReciteAssetStatus>(app)
            .iter()
            .any(|status| matches(&status.import))
        {
            return;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    panic!("the import never arrived");
}
