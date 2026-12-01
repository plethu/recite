//! `save`: players' saved sessions across dialogue patches.

use std::io::Write;
use std::path::Path;

use crate::args::SaveCommand;
use crate::error::CliError;
use crate::i18n::Messages;

mod impact;
mod inspect;

pub(crate) use crate::assets::Assets;

/// The published scene assets of a project, as `watch` last wrote them.
pub(crate) fn published_assets(
    project_root: &Path,
    manifest: &recite_config::ProjectManifest,
) -> Result<Assets, CliError> {
    manifest
        .source()
        .manifest()
        .scenes
        .iter()
        .map(|scene| scene.asset.as_str())
        .collect::<std::collections::BTreeSet<_>>()
        .into_iter()
        .map(|asset| {
            let dialogue = recite_build::read_compiled_asset(&project_root.join(asset))?;
            Ok((dialogue.header.asset_id.as_str().to_owned(), dialogue))
        })
        .collect()
}

/// Writes the readable save-impact report of `candidates` against `baselines`.
pub(crate) fn write_impact(
    out: &mut dyn Write,
    messages: &Messages,
    baselines: &Assets,
    candidates: &Assets,
) -> Result<(), CliError> {
    impact::write_reports(out, messages, baselines, candidates)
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
