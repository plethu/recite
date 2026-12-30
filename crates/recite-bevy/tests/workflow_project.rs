#![cfg(test)]

use std::{fs, path::Path};

use bevy_app::App;
use bevy_asset::{AssetPlugin, Assets, Handle};
use bevy_ecs::message::{MessageCursor, Messages};
use recite_bevy::{
    ReciteConditions, ReciteDialogueAsset, ReciteEffectMessage, ReciteLineMessage, ReciteOutput,
    ReciteOutputValue, ReciteOwner, RecitePlugin, RecitePromptMessage, ReciteRequest,
    ReciteRestore, ReciteStart,
};
use recite_compiler::compile::{CompileInput, CompileOptions, CompileRequest};
use recite_core::{
    ChoiceId,
    compiled::{CompiledAssetId, CompilerVersion, SourceMapId},
    schema::load_schema_manifest_str,
};
use recite_runtime::{ConditionValue, DialogueEvent, EffectAck, EffectMode};

fn asset(edited: bool) -> Result<ReciteDialogueAsset, Box<dyn std::error::Error>> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/realistic/v1-pack");
    let schema = load_schema_manifest_str(
        "schema/realistic.schema.json",
        &fs::read_to_string(root.join("schema/realistic.schema.json"))?,
    )
    .schema
    .ok_or("fixture schema")?;
    let mut files = fs::read_dir(root.join("src"))?
        .map(|entry| entry.map(|entry| entry.path()))
        .collect::<Result<Vec<_>, _>>()?;
    files.sort();
    let inputs = files
        .iter()
        .map(|path| {
            let mut source = fs::read_to_string(path)?;
            if edited {
                source = source.replace("The case narrows", "The case turns");
            }
            Ok(CompileInput::new(
                format!(
                    "src/{}",
                    path.file_name()
                        .ok_or("source filename")?
                        .to_str()
                        .ok_or("UTF-8 source filename")?
                ),
                source,
            ))
        })
        .collect::<Result<Vec<_>, Box<dyn std::error::Error>>>()?;
    let options = CompileOptions::new(
        CompilerVersion::new("0.1.0")?,
        CompiledAssetId::new("workflow")?,
        SourceMapId::new("workflow.map")?,
        schema.canonical_fingerprint(),
    );
    let report = CompileRequest::new(inputs, options, Some(&schema)).asset()?;
    assert_eq!(report.diagnostics, []);
    Ok(ReciteDialogueAsset::from_bytes(
        &report.asset.ok_or("compiled asset")?.messagepack,
    )?)
}

fn send(
    app: &mut App,
    cursor: &mut MessageCursor<ReciteOutput>,
    request: ReciteRequest,
) -> ReciteOutputValue {
    app.world_mut()
        .resource_mut::<Messages<ReciteRequest>>()
        .write(request);
    app.update();
    cursor
        .read(app.world().resource::<Messages<ReciteOutput>>())
        .last()
        .expect("request output")
        .value
        .clone()
}

fn resumed(output: ReciteOutputValue) -> Vec<DialogueEvent> {
    match output {
        ReciteOutputValue::Resumed { events, .. } => events,
        other => panic!("expected a resumed save, got {other:?}"),
    }
}

fn batch(output: ReciteOutputValue) -> Vec<DialogueEvent> {
    match output {
        ReciteOutputValue::Dialogue(events) => events,
        other => panic!("expected dialogue, got {other:?}"),
    }
}

fn start(handle: Handle<ReciteDialogueAsset>, block: &str) -> ReciteRequest {
    let mut start = ReciteStart::new(handle);
    start.block_id = Some(block.to_owned());
    ReciteRequest::Start(start)
}

#[test]
fn maintained_workflow_plays_on_across_a_snapshot_and_a_refresh()
-> Result<(), Box<dyn std::error::Error>> {
    let mut app = App::new();
    app.add_plugins((AssetPlugin::default(), RecitePlugin));
    for name in ["object_seen", "trust_at_least", "has_item"] {
        app.world_mut()
            .resource_mut::<ReciteConditions>()
            .register(name, |_, _| Ok(ConditionValue::Bool(true)));
    }
    let handle = app
        .world_mut()
        .resource_mut::<Assets<ReciteDialogueAsset>>()
        .add(asset(false)?);
    app.update();
    let mut cursor = MessageCursor::default();
    let first = batch(send(
        &mut app,
        &mut cursor,
        start(handle.clone(), "arrival"),
    ));
    let pending = first
        .iter()
        .find_map(|event| match event {
            DialogueEvent::Effect(effect) if effect.mode == EffectMode::Blocking => {
                Some(effect.id.clone())
            }
            _ => None,
        })
        .ok_or("blocking effect")?;
    let save = match send(&mut app, &mut cursor, ReciteRequest::Snapshot) {
        ReciteOutputValue::Snapshot(bytes) => bytes,
        other => panic!("expected snapshot: {other:?}"),
    };
    send(&mut app, &mut cursor, ReciteRequest::End);
    let restored = resumed(send(
        &mut app,
        &mut cursor,
        ReciteRequest::Restore(ReciteRestore::new(handle.clone(), save)),
    ));
    assert!(
        restored
            .iter()
            .any(|event| matches!(event, DialogueEvent::Effect(effect) if effect.id == pending))
    );
    let mut effects = MessageCursor::<ReciteEffectMessage>::default();
    let [restored_effect] = effects
        .read(app.world().resource::<Messages<ReciteEffectMessage>>())
        .collect::<Vec<_>>()
        .try_into()
        .expect("one restored effect");
    assert_eq!(restored_effect.effect.id, pending);
    let prompt = batch(send(
        &mut app,
        &mut cursor,
        ReciteRequest::AcknowledgeEffect {
            effect: pending,
            ack: EffectAck::Completed,
        },
    ));
    assert!(prompt.iter().any(|event| matches!(event, DialogueEvent::Prompt { line: Some(line), choices } if line.source_text.contains("LACUNA") && choices.len() == 3)));
    let mut prompts = MessageCursor::<RecitePromptMessage>::default();
    let [projected_prompt] = prompts
        .read(app.world().resource::<Messages<RecitePromptMessage>>())
        .collect::<Vec<_>>()
        .try_into()
        .expect("one prompt");
    let prompt_line = projected_prompt.line.as_ref().expect("prompt line");
    assert!(matches!(
        &prompt[projected_prompt.position.get()],
        DialogueEvent::Prompt { line: Some(line), choices }
            if line == prompt_line && choices == &projected_prompt.choices
    ));
    let mut lines = MessageCursor::<ReciteLineMessage>::default();
    assert!(
        lines
            .read(app.world().resource::<Messages<ReciteLineMessage>>())
            .all(|message| message.line.id != prompt_line.id)
    );
    let original_revision = app
        .world()
        .resource::<ReciteOwner>()
        .active_revision()
        .cloned();
    app.world_mut()
        .resource_mut::<Assets<ReciteDialogueAsset>>()
        .insert(handle.id(), asset(true)?)?;
    app.update();
    app.update();
    let moved =
        app.world().resource::<ReciteOwner>().active_revision() != original_revision.as_ref();
    assert_eq!(moved, cfg!(debug_assertions));
    let choice = batch(send(
        &mut app,
        &mut cursor,
        ReciteRequest::SelectChoice(ChoiceId::new("wpgvzx4")?),
    ));
    assert_ne!(choice, []);
    send(&mut app, &mut cursor, ReciteRequest::End);
    let fresh = batch(send(&mut app, &mut cursor, start(handle, "arrival_return")));
    assert!(fresh.iter().any(|event| matches!(event, DialogueEvent::Line(line) if line.source_text.starts_with("The case turns"))));
    assert_ne!(
        app.world().resource::<ReciteOwner>().active_revision(),
        original_revision.as_ref()
    );
    Ok(())
}
