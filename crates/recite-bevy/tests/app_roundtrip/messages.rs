use bevy_app::Update;
use bevy_ecs::entity::Entity;
use bevy_ecs::message::{Message, MessageReader};
use bevy_ecs::resource::Resource;
use bevy_ecs::schedule::IntoScheduleConfigs;
use bevy_ecs::system::ResMut;
use recite_bevy::{
    ReciteEffectMessage, ReciteEndingMessage, ReciteErrorMessage, ReciteLineMessage,
    RecitePromptMessage, ReciteResumeFallbackMessage, ReciteSession, ReciteSessionRequest,
    ReciteSet,
};
use recite_runtime::resume::ResumeFallbackReason;

use super::{App, Messages, ReciteConditions, ReciteOutput, ReciteOutputValue, ReciteRequest};
use super::{ConditionValue, ReciteRestore, add_asset, app, compiled, request};

const SOURCE: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../fixtures/recite/valid/adapter_conformance/runtime_surface.recite"
));
const ASSET: &str = "dialogue/runtime_surface.recitec";

fn drain<M: Message>(app: &mut App) -> Vec<M> {
    app.world_mut()
        .resource_mut::<Messages<M>>()
        .drain()
        .collect()
}

fn assert_no_projection(app: &mut App) {
    assert!(drain::<ReciteLineMessage>(app).is_empty());
    assert!(drain::<RecitePromptMessage>(app).is_empty());
    assert!(drain::<ReciteEffectMessage>(app).is_empty());
    assert!(drain::<ReciteEndingMessage>(app).is_empty());
    assert!(drain::<ReciteErrorMessage>(app).is_empty());
    assert!(drain::<ReciteResumeFallbackMessage>(app).is_empty());
}

fn fixture_app() -> App {
    let mut app = app();
    app.world_mut()
        .resource_mut::<ReciteConditions>()
        .register("trusts", |_, _| Ok(ConditionValue::Bool(false)));
    app
}

#[derive(Resource, Default)]
struct Lines(Vec<(Option<Entity>, String)>);

fn read_lines(mut lines: MessageReader<ReciteLineMessage>, mut seen: ResMut<Lines>) {
    for message in lines.read() {
        seen.0.push((message.session, message.line.text.clone()));
    }
}

#[test]
fn kinds_are_available_in_output_in_the_order_sessions_write_them()
-> Result<(), Box<dyn std::error::Error>> {
    let mut app = fixture_app();
    app.init_resource::<Lines>()
        .add_systems(Update, read_lines.in_set(ReciteSet::Output));
    let handle = add_asset(&mut app, &compiled(SOURCE, ASSET)?)?;
    let first = app.world_mut().spawn(ReciteSession::default()).id();
    let second = app.world_mut().spawn(ReciteSession::default()).id();

    for session in [second, first] {
        app.world_mut().write_message(ReciteSessionRequest::new(
            session,
            ReciteRequest::start(handle.clone()),
        ));
    }
    app.world_mut().write_message(ReciteRequest::start(handle));
    app.world_mut().write_message(ReciteRequest::RecheckPrompt);
    app.update();

    let sessions = [None, Some(second), Some(first)];
    assert_eq!(
        app.world().resource::<Lines>().0,
        sessions.map(|session| (session, "Intro line.".to_owned()))
    );
    let lines = drain::<ReciteLineMessage>(&mut app);
    let effects = drain::<ReciteEffectMessage>(&mut app);
    let prompts = drain::<RecitePromptMessage>(&mut app);
    assert_eq!(lines.len(), 3);
    assert_eq!(effects.len(), 3);
    assert_eq!(prompts.len(), 4);
    assert_eq!(
        (
            prompts[1].session,
            prompts[1].sequence.get(),
            prompts[1].position.get()
        ),
        (None, 1, 0)
    );
    for (((line, effect), prompt), session) in lines
        .iter()
        .zip(&effects)
        .zip([&prompts[0], &prompts[2], &prompts[3]])
        .zip(sessions)
    {
        assert_eq!([line.session, effect.session, prompt.session], [session; 3]);
        assert_eq!(
            [
                line.sequence.get(),
                effect.sequence.get(),
                prompt.sequence.get()
            ],
            [0; 3]
        );
        assert_eq!(
            [
                line.position.get(),
                effect.position.get(),
                prompt.position.get()
            ],
            [0, 1, 2]
        );
        assert_eq!(effect.effect.function, "intro_sfx");
        assert!(!prompt.choices[1].availability.is_available());
    }
    app.update();
    assert_eq!(app.world().resource::<Lines>().0.len(), 3);
    assert_no_projection(&mut app);
    Ok(())
}

#[test]
fn restore_projects_a_prompt_or_a_fallback_and_errors_keep_the_handle()
-> Result<(), Box<dyn std::error::Error>> {
    let mut app = fixture_app();
    let handle = add_asset(&mut app, &compiled(SOURCE, ASSET)?)?;
    let removed = SOURCE.replace(":: start default", ":: opening default");
    let revised = add_asset(&mut app, &compiled(&removed, ASSET)?)?;

    request(&mut app, ReciteRequest::start(handle.clone()));
    drain::<ReciteLineMessage>(&mut app);
    drain::<ReciteEffectMessage>(&mut app);
    drain::<RecitePromptMessage>(&mut app);
    drain::<ReciteOutput>(&mut app);

    request(&mut app, ReciteRequest::Snapshot);
    let [output] = <[_; 1]>::try_from(drain::<ReciteOutput>(&mut app)).expect("snapshot output");
    let ReciteOutputValue::Snapshot(snapshot) = output.value else {
        panic!("expected snapshot");
    };
    assert_no_projection(&mut app);

    request(&mut app, ReciteRequest::End);
    assert_no_projection(&mut app);
    let missing = app.world_mut().spawn_empty().id();
    app.world_mut()
        .write_message(ReciteSessionRequest::new(missing, ReciteRequest::Snapshot));
    app.update();
    assert_no_projection(&mut app);

    request(
        &mut app,
        ReciteRequest::Restore(ReciteRestore::new(handle.clone(), snapshot.clone())),
    );
    let [prompt] =
        <[_; 1]>::try_from(drain::<RecitePromptMessage>(&mut app)).expect("restored prompt");
    let output = drain::<ReciteOutput>(&mut app)
        .pop()
        .expect("restored output");
    assert!(matches!(output.value, ReciteOutputValue::Resumed { .. }));
    assert_eq!(
        (prompt.session, prompt.sequence, prompt.position.get()),
        (None, output.sequence, 0)
    );
    assert_no_projection(&mut app);

    request(&mut app, ReciteRequest::End);
    request(
        &mut app,
        ReciteRequest::Restore(ReciteRestore::new(revised, snapshot)),
    );
    let [fallback] =
        <[_; 1]>::try_from(drain::<ReciteResumeFallbackMessage>(&mut app)).expect("fallback");
    let output = drain::<ReciteOutput>(&mut app)
        .pop()
        .expect("fallback output");
    assert!(matches!(output.value, ReciteOutputValue::ResumeFallback(_)));
    assert_eq!(
        (fallback.session, fallback.sequence),
        (None, output.sequence)
    );
    assert_eq!(fallback.fallback.reason, ResumeFallbackReason::BlockRemoved);
    assert_no_projection(&mut app);

    request(
        &mut app,
        ReciteRequest::Restore(ReciteRestore::new(handle.clone(), Vec::new())),
    );
    let [error] = <[_; 1]>::try_from(drain::<ReciteErrorMessage>(&mut app)).expect("error");
    let output = drain::<ReciteOutput>(&mut app).pop().expect("error output");
    assert!(matches!(output.value, ReciteOutputValue::Error { .. }));
    assert_eq!(
        (error.session, error.sequence, error.handle_id),
        (None, output.sequence, Some(handle.id()))
    );
    assert_no_projection(&mut app);
    Ok(())
}
