use std::fs;

use bevy_app::App;
use bevy_asset::{AssetPlugin, Assets};
use bevy_ecs::message::MessageCursor;
use recite_bevy::{
    ReciteConditions, ReciteDialogueAsset, ReciteInterpolation, ReciteOutputValue, RecitePlugin,
    ReciteRequest,
};
use recite_compiler::compile::{CompileInput, CompileOptions, CompileRequest};
use recite_core::{
    ChoiceId, ScalarValue, Value,
    compiled::{CompiledAssetId, CompilerVersion, SourceMapId},
    schema::load_schema_manifest_str,
};
use recite_runtime::{
    ConditionArgument, ConditionValue, DialogueArgument, DialogueEvent, EffectMode,
};

use super::support::{TestResult, send, workspace_path};

fn fixture_asset() -> TestResult<ReciteDialogueAsset> {
    let schema_path = "fixtures/schema/valid/multilingual_scene.json";
    let source_path = "fixtures/recite/valid/adapter_conformance/multilingual_scene.recite";
    let report = load_schema_manifest_str(
        schema_path,
        &fs::read_to_string(workspace_path(schema_path))?,
    );
    assert!(report.diagnostics.is_empty(), "{:?}", report.diagnostics);
    let schema = report.schema.ok_or("missing multilingual scene schema")?;
    let options = CompileOptions::new(
        CompilerVersion::new("0.1.0")?,
        CompiledAssetId::new("dialogue/multilingual_scene.recitec")?,
        SourceMapId::new("multilingual_scene.map")?,
        schema.canonical_fingerprint(),
    );
    let source = fs::read_to_string(workspace_path(source_path))?;
    let report = CompileRequest::new(
        [CompileInput::new(source_path, &source)],
        options,
        Some(&schema),
    )
    .asset()?;
    assert!(report.diagnostics.is_empty(), "{:?}", report.diagnostics);
    let asset = report.asset.ok_or("missing compiled multilingual scene")?;
    Ok(ReciteDialogueAsset::from_bytes(&asset.messagepack)?)
}

#[test]
fn multilingual_scene_preserves_names_and_values_in_play() -> TestResult<()> {
    let mut app = App::new();
    app.add_plugins((AssetPlugin::default(), RecitePlugin));
    let asset = app
        .world_mut()
        .resource_mut::<Assets<ReciteDialogueAsset>>()
        .add(fixture_asset()?);
    app.world_mut()
        .resource_mut::<ReciteConditions>()
        .register("鍵がある", |_, query| {
            assert_eq!(query.function(), "鍵がある");
            assert_eq!(
                query.arguments().iter().collect::<Vec<_>>(),
                [ConditionArgument::Identifier("金")]
            );
            Ok(ConditionValue::Bool(true))
        });
    app.world_mut()
        .resource_mut::<ReciteInterpolation>()
        .0
        .insert("نام\u{200c}کاربر".to_owned(), ScalarValue::from("لیلا"));
    app.update();

    let mut cursor = MessageCursor::default();
    let opening = send(&mut app, &mut cursor, ReciteRequest::start(asset))?;
    let ReciteOutputValue::Dialogue(events) = opening.value else {
        panic!("expected opening dialogue, got {:?}", opening.value);
    };
    let [
        DialogueEvent::Prompt {
            line: None,
            choices,
        },
    ] = events.as_slice()
    else {
        panic!("expected opening prompt, got {events:?}");
    };
    let [choice] = choices.as_slice() else {
        panic!("expected one choice, got {choices:?}");
    };
    assert_eq!(choice.id.as_str(), "open_door");
    assert!(choice.availability.is_available());

    let selected = send(
        &mut app,
        &mut cursor,
        ReciteRequest::SelectChoice(ChoiceId::new("open_door")?),
    )?;
    let ReciteOutputValue::Dialogue(events) = selected.value else {
        panic!("expected selected dialogue, got {:?}", selected.value);
    };
    let [
        DialogueEvent::Effect(effect),
        DialogueEvent::Line(line),
        DialogueEvent::End { deferred_effects },
    ] = events.as_slice()
    else {
        panic!("expected immediate effect, line and end, got {events:?}");
    };
    assert_eq!(effect.mode, EffectMode::Immediate);
    assert_eq!(effect.function, "افتح");
    assert_eq!(
        effect.args,
        [
            DialogueArgument::Identifier("синий".to_owned()),
            DialogueArgument::Integer(2)
        ]
    );
    assert_eq!(line.id.as_str(), "door_open");
    assert_eq!(
        line.source_text,
        "[強調]Bonjour, {نام\u{200c}کاربر}![/強調]"
    );
    assert_eq!(line.text, "[強調]Bonjour, لیلا![/強調]");
    assert_eq!(
        line.speaker.as_ref().map(|speaker| speaker.as_str()),
        Some("दीपा")
    );
    let [metadata] = line.metadata.as_slice() else {
        panic!("expected one metadata entry, got {:?}", line.metadata);
    };
    assert_eq!(metadata.key, "tonalité");
    assert_eq!(metadata.value, Value::from(ScalarValue::from("calme")));
    assert_eq!(deferred_effects.as_slice(), []);
    Ok(())
}
