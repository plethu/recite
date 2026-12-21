//! The scene a fixture runs: the one its `[dialogue] scene` names, or every scene of the project
//! when it names none.

use std::collections::BTreeSet;
use std::io::Write;
use std::path::Path;

use recite_config::discover_project;
use recite_core::project::ProjectScene;
use recite_fixture::RuntimeFixture;

use super::paths::display_path;
use super::project_runs::{Scene, scenes_of};
use crate::error::{CliError, ProjectDefaultError};
use crate::i18n::{Messages, MsgId};

/// The scene `fixture`, read from `path`, names among `scenes`; none when it names none.
pub(crate) fn fixture_scene<'a>(
    scenes: &'a [ProjectScene],
    path: &Path,
    fixture: &RuntimeFixture,
) -> Result<Option<&'a ProjectScene>, CliError> {
    let Some(id) = fixture.scene() else {
        return Ok(None);
    };
    match scenes.iter().find(|scene| scene.id == id) {
        Some(scene) => Ok(Some(scene)),
        None => Err(ProjectDefaultError::FixtureSceneUnknown {
            fixture: display_path(path),
            scene: id.to_owned(),
            scenes: scenes.iter().map(|scene| scene.id.clone()).collect(),
        }
        .into()),
    }
}

/// Warns that the fixture at `path` names no scene when `scenes` start at more than one block,
/// since it then runs from each of them.
pub(crate) fn warn_unnamed_scene(
    scenes: &[ProjectScene],
    path: &Path,
    stderr: &mut dyn Write,
    messages: &Messages,
) -> Result<(), CliError> {
    let starts = scenes
        .iter()
        .map(|scene| scene.block.as_str())
        .collect::<BTreeSet<_>>();
    if starts.len() > 1 {
        writeln!(
            stderr,
            "{}",
            messages.format(
                MsgId::CliWarningFixtureSceneUnnamed,
                [("fixture", display_path(path))]
            )
        )?;
    }
    Ok(())
}

/// Warns that the fixture at `path` still keys its choices by prompt.
pub(crate) fn warn_keyed_choices(
    path: &Path,
    fixture: &RuntimeFixture,
    stderr: &mut dyn Write,
    messages: &Messages,
) -> Result<(), CliError> {
    if fixture.keys_replies_by_prompt() {
        writeln!(
            stderr,
            "{}",
            messages.format(
                MsgId::CliWarningFixtureChoicesKeyed,
                [("fixture", display_path(path))]
            )
        )?;
    }
    Ok(())
}

/// The scene the fixture at `path` names, with its asset and start block, in the project around
/// the fixture. None when the fixture names none.
pub(crate) fn named_scene(path: &Path) -> Result<Option<Scene>, CliError> {
    let fixture = recite_fixture::load_fixture(path)?;
    if fixture.scene().is_none() {
        return Ok(None);
    }
    let start = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let project =
        discover_project(start).map_err(|source| CliError::ProjectDiscovery { source })?;
    let declared = &project.manifest().source().manifest().scenes;
    let Some(named) = fixture_scene(declared, path, &fixture)? else {
        return Ok(None);
    };
    Ok(scenes_of(&project)
        .into_iter()
        .find(|scene| scene.ids.contains(&named.id)))
}
