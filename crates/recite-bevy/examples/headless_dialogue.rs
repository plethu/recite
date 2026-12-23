//! Run with `cargo run -p recite-bevy --example headless_dialogue`.
//! Compilation here is authoring-only: `recite-compiler` is a dev dependency.

use std::io;

use bevy_app::App;
use bevy_asset::{AssetPlugin, Assets, Handle};
use bevy_ecs::{
    message::{MessageCursor, Messages},
    resource::Resource,
    system::{In, ResMut},
};
use recite_bevy::{
    ReciteAck, ReciteAppExt, ReciteCatalog, ReciteCondition, ReciteConditionCall,
    ReciteDialogueAsset, ReciteEffect, ReciteEffectCall, ReciteOutput, ReciteOutputValue,
    RecitePlugin, ReciteRequest, ReciteRestore, ReciteSchema, ReciteStart, unhandled_calls,
};
use recite_compiler::compile::{CompileInput, CompileOptions, CompileRequest};
use recite_core::{
    ChoiceId, LocaleId,
    compiled::{CompiledAssetId, CompilerVersion, SourceMapId},
    schema::{ProducerIdentity, load_schema_manifest_str},
};
use recite_runtime::{DialogueEvent, localisation::TextDomain};

#[derive(ReciteCondition)]
struct HasClearance;

#[derive(ReciteEffect)]
#[recite(immediate)]
struct PlayChime;

#[derive(ReciteEffect)]
#[recite(blocking)]
struct GrantKey;

#[derive(ReciteEffect)]
#[recite(deferred)]
struct MarkSeen;

#[derive(Resource)]
struct Clearance(bool);

/// The key being handed over, which the conversation waits for.
#[derive(Resource, Default)]
struct Handover(Option<ReciteAck>);

fn has_clearance(call: &ReciteConditionCall<HasClearance>) -> bool {
    call.world.resource::<Clearance>().0
}

fn play_chime(_: In<ReciteEffectCall<PlayChime>>) {
    println!("game plays the chime");
}

fn grant_key(In(call): In<ReciteEffectCall<GrantKey>>, mut handover: ResMut<Handover>) {
    println!("game starts handing over the key");
    handover.0 = Some(call.ack);
}

fn mark_seen(_: In<ReciteEffectCall<MarkSeen>>) {
    println!("game marks the scene as seen");
}

fn schema() -> Result<ReciteSchema, recite_bevy::SchemaRegistrationError> {
    let mut schema = ReciteSchema::new();
    schema.declare_condition::<HasClearance>()?;
    schema.declare_effect::<PlayChime>()?;
    schema.declare_effect::<GrantKey>()?;
    schema.declare_effect::<MarkSeen>()?;
    Ok(schema)
}

fn compile(
    source: &str,
    schema: &ReciteSchema,
) -> Result<ReciteDialogueAsset, Box<dyn std::error::Error>> {
    let options = CompileOptions::new(
        CompilerVersion::new("0.1.0")?,
        CompiledAssetId::new("dialogue/demo.recitec")?,
        SourceMapId::new("demo-source-map")?,
        schema.schema().canonical_fingerprint(),
    );
    let report = CompileRequest::new(
        [CompileInput::new("dialogue/demo.recite", source)],
        options,
        Some(schema.schema()),
    )
    .asset()?;
    if !report.diagnostics.is_empty() {
        return Err(io::Error::other(format!(
            "schema or dialogue diagnostics: {:?}",
            report.diagnostics
        ))
        .into());
    }
    let bytes = report
        .asset
        .ok_or_else(|| io::Error::other("no compiled dialogue"))?
        .messagepack;
    Ok(ReciteDialogueAsset::from_bytes(&bytes)?)
}

fn send(
    app: &mut App,
    cursor: &mut MessageCursor<ReciteOutput>,
    request: ReciteRequest,
) -> Vec<ReciteOutput> {
    app.world_mut()
        .resource_mut::<Messages<ReciteRequest>>()
        .write(request);
    app.update();
    cursor
        .read(app.world().resource::<Messages<ReciteOutput>>())
        .cloned()
        .collect()
}

fn batch(outputs: &[ReciteOutput]) -> Result<&[DialogueEvent], io::Error> {
    match outputs.first().map(|output| &output.value) {
        Some(ReciteOutputValue::Dialogue(events)) => Ok(events),
        Some(ReciteOutputValue::Error { error, .. }) => Err(io::Error::other(error.clone())),
        _ => Err(io::Error::other("expected dialogue output")),
    }
}

/// The first batch of a restored save, or what the game must do instead.
fn resumed(outputs: &[ReciteOutput]) -> Result<&[DialogueEvent], io::Error> {
    match outputs.first().map(|output| &output.value) {
        Some(ReciteOutputValue::Resumed { report, events }) => {
            println!("save resumed ({:?})", report.level);
            Ok(events)
        }
        Some(ReciteOutputValue::ResumeFallback(fallback)) => Err(io::Error::other(format!(
            "save could not resume in block `{}`: {:?}",
            fallback.block_id, fallback.reason
        ))),
        Some(ReciteOutputValue::Error { error, .. }) => Err(io::Error::other(error.clone())),
        _ => Err(io::Error::other("expected restore output")),
    }
}

fn snapshot(outputs: &[ReciteOutput]) -> Result<Vec<u8>, io::Error> {
    match outputs.first().map(|output| &output.value) {
        Some(ReciteOutputValue::Snapshot(bytes)) => Ok(bytes.clone()),
        _ => Err(io::Error::other("expected session snapshot")),
    }
}

fn start(handle: Handle<ReciteDialogueAsset>) -> Result<ReciteRequest, Box<dyn std::error::Error>> {
    let mut start = ReciteStart::new(handle);
    start.locale = Some(LocaleId::new("fr-FR")?);
    start.variant = Some("formal".to_owned());
    Ok(ReciteRequest::Start(start))
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let schema = schema()?;
    let generated_manifest = schema
        .export_json_with_producer(ProducerIdentity::new("bevy", "recite-demo/schema")?)
        .map_err(|diagnostics| io::Error::other(format!("invalid host schema: {diagnostics:?}")))?;
    assert!(generated_manifest.contains("has_clearance"));
    let generated = load_schema_manifest_str("demo-schema.json", &generated_manifest);
    let metadata = generated
        .schema
        .ok_or_else(|| io::Error::other("generated schema failed canonical reload"))?
        .producer_metadata
        .ok_or_else(|| io::Error::other("generated schema lacks producer metadata"))?;
    assert_eq!(
        metadata
            .producer
            .ok_or_else(|| io::Error::other("generated schema lacks producer"))?
            .kind(),
        "bevy"
    );
    assert_eq!(metadata.producer_fingerprints.len(), 1);

    let source = include_str!("assets/demo.recite");
    let mut app = App::new();
    app.add_plugins((AssetPlugin::default(), RecitePlugin));
    app.insert_resource(Clearance(true))
        .init_resource::<Handover>()
        .add_recite_condition(has_clearance)
        .add_recite_effect(play_chime)
        .add_recite_effect(grant_key)
        .add_recite_effect(mark_seen);
    app.world_mut()
        .resource_mut::<ReciteCatalog>()
        .0
        .insert_for_domain(
            &LocaleId::new("fr-FR")?,
            TextDomain::Line,
            "ffee6p8",
            "Welcome.",
            "Bienvenue.",
            Some("formal"),
        )?;
    let dialogue = compile(source, &schema)?;
    assert_eq!(unhandled_calls(app.world(), &dialogue), []);
    let handle = app
        .world_mut()
        .resource_mut::<Assets<ReciteDialogueAsset>>()
        .add(dialogue);
    app.update();
    let mut cursor = MessageCursor::<ReciteOutput>::default();

    let opening = send(&mut app, &mut cursor, start(handle.clone())?);
    let first = batch(&opening)?;
    assert!(matches!(&first[0], DialogueEvent::Line(line) if line.text == "Bienvenue."));
    let prompt_save = snapshot(&send(&mut app, &mut cursor, ReciteRequest::Snapshot))?;
    send(&mut app, &mut cursor, ReciteRequest::End);
    let mut restore = ReciteRestore::new(handle.clone(), prompt_save.clone());
    restore.variant = Some("formal".to_owned());
    resumed(&send(
        &mut app,
        &mut cursor,
        ReciteRequest::Restore(restore),
    ))?;

    send(
        &mut app,
        &mut cursor,
        ReciteRequest::SelectChoice(ChoiceId::new("rthh7ab")?),
    );
    let blocked_save = snapshot(&send(&mut app, &mut cursor, ReciteRequest::Snapshot))?;
    send(&mut app, &mut cursor, ReciteRequest::End);
    let mut restore = ReciteRestore::new(handle.clone(), blocked_save);
    restore.variant = Some("formal".to_owned());
    resumed(&send(
        &mut app,
        &mut cursor,
        ReciteRequest::Restore(restore),
    ))?;
    // The restored save asked for the key again, so the handover starts over.
    let handover = app.world_mut().resource_mut::<Handover>().0.take();
    let handed_over = handover.ok_or_else(|| io::Error::other("expected a blocking effect"))?;
    handed_over.complete(&mut app.world_mut().commands());
    app.world_mut().flush();
    app.update();
    let ending = cursor
        .read(app.world().resource::<Messages<ReciteOutput>>())
        .cloned()
        .collect::<Vec<_>>();
    assert!(
        batch(&ending)?
            .iter()
            .any(|event| matches!(event, DialogueEvent::End { .. }))
    );

    // The authoring loop rebuilds changed source, then Bevy accepts that new
    // revision. This conversation has ended, so the next one plays it.
    let changed = source.replace("Welcome.", "Welcome back.");
    let refreshed = compile(&changed, &schema)?;
    app.world_mut()
        .resource_mut::<Assets<ReciteDialogueAsset>>()
        .insert(handle.id(), refreshed)?;
    app.update();
    app.update();
    send(&mut app, &mut cursor, ReciteRequest::End);
    let next = send(&mut app, &mut cursor, start(handle.clone())?);
    assert!(
        matches!(&batch(&next)?[0], DialogueEvent::Line(line) if line.source_text == "Welcome back.")
    );
    println!("next session uses rebuilt compiled revision");

    // A player's save from before the patch resumes in the rebuilt revision:
    // only text changed, so the pending prompt is presented again in place.
    send(&mut app, &mut cursor, ReciteRequest::End);
    let mut restore = ReciteRestore::new(handle, prompt_save);
    restore.variant = Some("formal".to_owned());
    let restored = send(&mut app, &mut cursor, ReciteRequest::Restore(restore));
    assert!(matches!(
        resumed(&restored)?,
        [DialogueEvent::Prompt { .. }]
    ));
    Ok(())
}
