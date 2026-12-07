use std::io::{self, IsTerminal, Write};
use std::path::Path;

use recite_config::discover_project;
use recite_core::compiled::CompiledDialogue;

use crate::args::{PlayArgs, PlayUi};
use crate::dialogue_locale::{LoadedDialoguePreview, dialogue_preview_from_play_args};
use crate::error::{CliError, ProjectDefaultError};
use crate::i18n::{Messages, MsgId};
use crate::runtime_fixture::load_compiled_asset;
use crate::tui::TuiSettings;

mod choice_selection;
mod plain;
mod plain_choice;
mod plain_input;
mod plain_output;
mod plain_ui;
mod preview;
mod tui;

pub(crate) fn run_play_command(
    args: PlayArgs,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> Result<(), CliError> {
    let settings = TuiSettings::load(args.keymap)?;
    let messages = Messages::load(&settings.locale)?;
    let target = args.target.as_deref().unwrap_or(Path::new("."));
    let (asset, block) = if target.is_dir() {
        play_project(target, args.scene.as_deref(), args.block, stderr, &messages)?
    } else if args.scene.is_some() {
        return Err(ProjectDefaultError::SceneNeedsProject.into());
    } else if target
        .extension()
        .is_some_and(|extension| extension == "recite")
    {
        return Err(ProjectDefaultError::PlaySource {
            path: crate::fs::display_path(target),
        }
        .into());
    } else {
        let asset = load_compiled_asset(target)?;
        (
            asset,
            crate::fs::start_block(target, args.block.as_deref())?,
        )
    };
    let dialogue_preview = dialogue_preview_from_play_args(args.locale, args.catalog)?
        .map(LoadedDialoguePreview::load)
        .transpose()?;
    let dialogue_preview = dialogue_preview
        .as_ref()
        .map(LoadedDialoguePreview::traversal_preview);
    match resolve_ui(args.ui)? {
        ResolvedUi::Plain => {
            plain::run_plain_stdio(&asset, &block, stdout, &messages, dialogue_preview)
        }
        ResolvedUi::Tui => {
            if !io::stdin().is_terminal() || !io::stdout().is_terminal() {
                return Err(CliError::PlayTuiRequiresTerminal);
            }
            writeln!(stderr, "{}", messages.text(MsgId::PlayTuiStarting))?;
            tui::run_tui_stdio(&asset, &block, settings, messages, dialogue_preview)
        }
    }
}

/// Builds the project in memory and starts its chosen scene, the first one by default.
fn play_project(
    root: &Path,
    scene: Option<&str>,
    block: Option<String>,
    stderr: &mut dyn Write,
    messages: &Messages,
) -> Result<(CompiledDialogue, String), CliError> {
    let discovery =
        discover_project(root).map_err(|source| CliError::ProjectDiscovery { source })?;
    let scenes = &discovery.manifest().source().manifest().scenes;
    let chosen = match scene {
        Some(id) => scenes.iter().find(|scene| scene.id == id).ok_or_else(|| {
            ProjectDefaultError::SceneUnknown {
                scene: id.to_owned(),
                scenes: scenes.iter().map(|scene| scene.id.clone()).collect(),
            }
        })?,
        None => scenes.first().ok_or(ProjectDefaultError::NoScenes)?,
    };
    let (asset_id, start) = (chosen.asset.clone(), chosen.block.clone());
    let asset = crate::assets::build_discovered(&discovery, stderr, messages)?
        .into_iter()
        .find_map(|(id, asset)| (id == asset_id).then_some(asset))
        .ok_or_else(|| CliError::MalformedCompiledAsset {
            reason: format!("the project build produced no {asset_id}"),
        })?;
    Ok((asset, block.unwrap_or(start)))
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum ResolvedUi {
    Tui,
    Plain,
}

fn resolve_ui(ui: PlayUi) -> Result<ResolvedUi, CliError> {
    match ui {
        PlayUi::Plain => Ok(ResolvedUi::Plain),
        PlayUi::Tui => Ok(ResolvedUi::Tui),
        PlayUi::Auto => {
            if io::stdin().is_terminal() && io::stdout().is_terminal() {
                Ok(ResolvedUi::Tui)
            } else {
                Ok(ResolvedUi::Plain)
            }
        }
    }
}
