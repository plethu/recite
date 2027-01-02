//! `save`: players' saved sessions across dialogue patches.

use std::collections::BTreeSet;
use std::io::Write;
use std::path::Path;

use crate::args::SaveCommand;
use crate::error::CliError;
use crate::i18n::Messages;

mod impact;
mod inspect;

pub(crate) use crate::assets::DialogueBuild;

/// The dialogue `watch` last published, and every scene asset ID it wrote it under. None when the
/// project declares no scenes. A build writes the same dialogue under each asset ID, so only one
/// asset is read.
pub(crate) fn published_dialogue(
    project_root: &Path,
    manifest: &recite_config::ProjectManifest,
) -> Result<Option<DialogueBuild>, CliError> {
    let mut seen = BTreeSet::new();
    let assets = manifest
        .source()
        .manifest()
        .scenes
        .iter()
        .filter(|scene| seen.insert(scene.asset.as_str()))
        .map(|scene| scene.asset.clone())
        .collect::<Vec<_>>();
    let Some(first) = assets.first() else {
        return Ok(None);
    };
    let dialogue = recite_build::materialize_compiled_asset(&project_root.join(first))?;
    Ok(Some(DialogueBuild::new(dialogue, assets)))
}

/// Writes the readable save-impact report of `candidate` against `baseline`.
pub(crate) fn write_impact(
    out: &mut dyn Write,
    messages: &Messages,
    baseline: &DialogueBuild,
    candidate: Option<DialogueBuild>,
) -> Result<(), CliError> {
    impact::write_reports(out, messages, baseline, candidate)
}

pub(super) fn run(
    command: SaveCommand,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
    messages: &Messages,
) -> Result<(), CliError> {
    match command {
        SaveCommand::Impact(args) => impact::run(&args, stdout, stderr, messages),
        SaveCommand::Inspect(args) => inspect::run(&args, stdout, messages),
    }
}
