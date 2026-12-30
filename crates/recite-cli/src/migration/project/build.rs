//! Prepare runtime assets from the same source text that will be published.
use recite_compiler::compile::{CompileError, CompileInput, CompileRequest};
use recite_core::{
    compiled::encode_compiled_dialogue_messagepack,
    project::{
        ProjectManifest, validate_project_manifest_source, validate_project_scene_references,
    },
    schema::ProjectSchema,
};
use recite_import::ImportReport;

use super::{MANIFEST, Readiness, manifest::Scene};
use crate::{error::CliError, fs::compile_options};

pub(super) type Assets = Vec<(String, Vec<u8>)>;

pub(super) fn assets(
    report: &ImportReport,
    scenes: &[Scene<'_>],
    manifest: &str,
    schema: Option<&ProjectSchema>,
) -> Result<(Assets, Readiness), CliError> {
    let manifest = ProjectManifest::load_str_with_spans(MANIFEST, manifest)
        .source
        .ok_or(CliError::Diagnostics)?;
    let mut playable = validate_project_manifest_source(&manifest, schema).is_empty();
    let mut sources = report.files.iter().collect::<Vec<_>>();
    sources.sort_unstable_by_key(|file| &file.path);

    let mut assets = Vec::with_capacity(scenes.len());
    let mut checked_scenes = false;
    for scene in scenes {
        let inputs = sources
            .iter()
            .map(|file| CompileInput::new(&file.path, &file.source));
        let options = compile_options(scene.asset.clone(), schema)?;
        let compiled = CompileRequest::new(inputs, options, schema).model()?;
        if let Some(dialogue) = compiled.dialogue {
            if playable && !checked_scenes {
                playable =
                    validate_project_scene_references(&manifest, &dialogue, schema).is_empty();
                checked_scenes = true;
            }
            let bytes = encode_compiled_dialogue_messagepack(&dialogue)
                .map_err(|error| CompileError::Serialization(error.to_string()))?;
            assets.push((scene.asset.clone(), bytes));
        } else {
            playable = false;
        }
    }
    let readiness = if playable {
        Readiness::Playable
    } else {
        Readiness::NeedsRepair
    };
    Ok((assets, readiness))
}
