//! Prepare runtime assets from the same source text that will be published.
use recite_compiler::compile::{CompileError, CompileInput, CompileOptions, CompileRequest};
use recite_core::{
    compiled::{
        CompiledAssetEncodeError, CompiledAssetHeader, CompiledDialogue,
        encode_compiled_dialogue_messagepack, encode_compiled_dialogue_messagepack_under,
    },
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
    let manifest_valid = validate_project_manifest_source(&manifest, schema).is_empty();
    let Some(first) = scenes.first() else {
        return Ok((Vec::new(), readiness(manifest_valid)));
    };

    let mut sources = report.files.iter().collect::<Vec<_>>();
    sources.sort_unstable_by_key(|file| &file.path);
    let inputs = sources
        .iter()
        .map(|file| CompileInput::new(&file.path, &file.source));
    let options = compile_options(first.asset.clone(), schema)?;
    let compiled = CompileRequest::new(inputs, options, schema).model()?;
    let Some(dialogue) = compiled.dialogue else {
        return Ok((Vec::new(), Readiness::NeedsRepair));
    };

    let playable = manifest_valid
        && validate_project_scene_references(&manifest, &dialogue, schema).is_empty();
    Ok((encode_assets(&dialogue, scenes)?, readiness(playable)))
}

fn readiness(playable: bool) -> Readiness {
    if playable {
        Readiness::Playable
    } else {
        Readiness::NeedsRepair
    }
}

fn encode_assets(dialogue: &CompiledDialogue, scenes: &[Scene<'_>]) -> Result<Assets, CliError> {
    let serialization =
        |error: CompiledAssetEncodeError| CompileError::Serialization(error.to_string());
    if let [scene] = scenes {
        let bytes = encode_compiled_dialogue_messagepack(dialogue).map_err(serialization)?;
        return Ok(vec![(scene.asset.clone(), bytes)]);
    }

    let mut headers = Vec::with_capacity(scenes.len());
    headers.push(dialogue.header.clone());
    for scene in &scenes[1..] {
        let options =
            CompileOptions::for_asset(&scene.asset, dialogue.header.schema_fingerprint.clone())?;
        headers.push(CompiledAssetHeader::messagepack_v0(
            options.compiler_version,
            options.asset_id,
            options.source_map_id,
            options.schema_fingerprint,
        ));
    }
    let bytes =
        encode_compiled_dialogue_messagepack_under(dialogue, &headers).map_err(serialization)?;
    Ok(scenes
        .iter()
        .zip(bytes)
        .map(|(scene, bytes)| (scene.asset.clone(), bytes))
        .collect())
}
