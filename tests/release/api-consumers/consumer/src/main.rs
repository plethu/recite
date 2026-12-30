use recite_adapter::{LoadedDialogue, SessionDriver, StartRequest};
use recite_bevy::{ReciteEffect, ReciteSchema};
use recite_build::build_dialogue;
use recite_compiler::authoring::BuildControl;
use recite_config::discover_project;
use recite_core::{
    StableId,
    ast::{SourceFile, Statement},
};
use recite_parser::parse;
use recite_runtime::{
    DialogueEvent, EmptyDialogueContext, LocaleResolution,
    preview::{PreviewEvent, PreviewInputs, PreviewOptions, PreviewSession},
};

const SCENE: &str = "dialogue/start.recite";

#[derive(ReciteEffect)]
#[recite(immediate)]
struct RingBell;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let stable_id = StableId::new("ycxgk0k")?;
    let parsed = parse(SCENE, include_str!("../dialogue/start.recite"));
    assert!(parsed.diagnostics().is_empty());

    let lowered = parsed.lower_source_file();
    assert!(lowered.diagnostics.is_empty());
    let ast: SourceFile = lowered.source_file;
    let Statement::Line(line) = &ast.blocks[0].statements[0] else {
        return Err("expected a source line".into());
    };
    assert_eq!(
        line.id.as_ref().map(|id| id.as_str()),
        Some(stable_id.as_str())
    );

    let project = discover_project(env!("CARGO_MANIFEST_DIR"))?;
    let build = build_dialogue(&project, &BuildControl::new())?.ok_or("missing scene")?;
    assert_eq!(build.assets(), ["compiled/station.recitec"]);

    let mut preview = PreviewSession::new(build.dialogue(), None, PreviewOptions::new())?;
    let output = preview.step(PreviewInputs::new());
    assert!(output.events().iter().any(
        |event| matches!(event, PreviewEvent::Line(line) if line.id.as_str() == stable_id.as_str())
    ));

    let loaded = LoadedDialogue::new(build.into_dialogue())?;
    let events = SessionDriver::new().start(
        StartRequest::new(&loaded),
        &EmptyDialogueContext,
        LocaleResolution::new(),
    )?;
    assert!(events.iter().any(
        |event| matches!(event, DialogueEvent::Line(line) if line.id.as_str() == stable_id.as_str())
    ));

    let mut schema = ReciteSchema::new();
    schema.declare_effect::<RingBell>()?;
    assert!(schema.schema().effects.contains_key("ring_bell"));
    Ok(())
}
