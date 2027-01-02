use std::io::{self, IsTerminal, Write};
use std::path::{Path, PathBuf};

use recite_config::discover_project;
use recite_core::compiled::CompiledDialogue;

use crate::args::{PlayArgs, PlayUi};
use crate::dialogue_locale::{LoadedDialoguePreview, dialogue_preview_from_play_args};
use crate::error::{CliError, ProjectDefaultError};
use crate::i18n::{Messages, MsgId};
use crate::runtime_fixture::{dialogue_preview_from_fixture, materialize_fixture_dialogue};
use crate::tui::TuiSettings;
use recite_fixture::RuntimeFixture;
use record::{FixtureFile, Recording};

mod choice_selection;
mod plain;
mod plain_choice;
mod plain_input;
mod plain_output;
mod plain_ui;
mod preview;
mod record;
mod tui;

pub(crate) fn run_play_command(
    args: PlayArgs,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> Result<(), CliError> {
    let settings = TuiSettings::load(args.keymap)?;
    let messages = Messages::load(&settings.locale)?;
    let file = args.record.map(FixtureFile::open).transpose()?;
    let fixture = file.as_ref().map(FixtureFile::fixture);
    let scene = args
        .scene
        .as_deref()
        .or_else(|| fixture.and_then(RuntimeFixture::scene));
    let target = match (args.target, &file) {
        (Some(target), _) => target,
        (None, Some(file)) => file.project()?,
        (None, None) => PathBuf::from("."),
    };
    let (asset, block, scene) = if target.is_dir() {
        play_project(&target, scene, args.block, stderr, &messages)?
    } else if args.scene.is_some() {
        return Err(ProjectDefaultError::SceneNeedsProject.into());
    } else if target
        .extension()
        .is_some_and(|extension| extension == "recite")
    {
        return Err(ProjectDefaultError::PlaySource {
            path: crate::fs::display_path(&target),
        }
        .into());
    } else {
        let asset = materialize_fixture_dialogue(&target)?;
        (
            asset,
            crate::fs::start_block(&target, args.block.as_deref())?,
            None,
        )
    };
    if let Some(file) = &file
        && args.scene.is_none()
    {
        let asset = target.is_file().then_some(target.as_path());
        file.check_scene(asset, &block, scene.as_deref())?;
    }
    let dialogue_preview = match dialogue_preview_from_play_args(args.locale, args.catalog)? {
        Some(chosen) => Some(chosen),
        None => fixture
            .map(dialogue_preview_from_fixture)
            .transpose()?
            .flatten(),
    };
    let dialogue_preview = dialogue_preview
        .map(LoadedDialoguePreview::load)
        .transpose()?;
    let dialogue_preview = dialogue_preview
        .as_ref()
        .map(LoadedDialoguePreview::traversal_preview);
    let mut recording = file
        .as_ref()
        .map(|file| Recording::new(file, scene, &asset));
    let played = match resolve_ui(args.ui)? {
        ResolvedUi::Plain => plain::run_plain_stdio(
            &asset,
            &block,
            stdout,
            &messages,
            dialogue_preview,
            recording.as_mut(),
        ),
        ResolvedUi::Tui => {
            if !io::stdin().is_terminal() || !io::stdout().is_terminal() {
                return Err(CliError::PlayTuiRequiresTerminal);
            }
            writeln!(stderr, "{}", messages.text(MsgId::PlayTuiStarting))?;
            tui::run_tui_stdio(
                &asset,
                &block,
                settings,
                &messages,
                dialogue_preview,
                recording.as_mut(),
            )
        }
    };
    if let Some(recording) = recording {
        recording.report(stderr, &messages)?;
    }
    played
}

/// Builds the project in memory and starts its chosen scene, the first one by default. A block other
/// than the scene's own names whichever scene does start there.
fn play_project(
    root: &Path,
    scene: Option<&str>,
    block: Option<String>,
    stderr: &mut dyn Write,
    messages: &Messages,
) -> Result<(CompiledDialogue, String, Option<String>), CliError> {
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
    let chosen = chosen.clone();
    let asset = crate::assets::build(&discovery, stderr, messages)?
        .map(|build| build.into_asset(&chosen.asset))
        .transpose()?
        .flatten()
        .ok_or_else(|| CliError::MalformedCompiledAsset {
            reason: format!("the project build produced no {}", chosen.asset),
        })?;
    Ok(match block {
        Some(block) => {
            let named = std::iter::once(&chosen)
                .chain(scenes)
                .find(|scene| scene.block == block && scene.asset == chosen.asset)
                .map(|scene| scene.id.clone());
            (asset, block, named)
        }
        None => (asset, chosen.block, Some(chosen.id)),
    })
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
