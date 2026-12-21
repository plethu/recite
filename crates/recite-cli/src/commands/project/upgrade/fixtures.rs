//! Fixtures that name no scene get the one they run: the project's only scene, or the one scene
//! where the fixture runs without reaching a prompt it has no choice for.

use std::io::Write;
use std::path::Path;

use recite_compiler::authoring::{ProjectUpgrade, RunFailure, RunOutcome};
use recite_config::ProjectDiscoveryReport;
use recite_core::project::ProjectScene;

use super::files::Change;
use super::recordings::compiled;
use crate::args::COVERAGE_MAX_STEPS;
use crate::commands::coverage::LoadedFixture;
use crate::commands::project_files::ProjectFiles;
use crate::error::CliError;
use crate::fs::display_path;
use crate::i18n::{Messages, MsgId};

/// A fixture the upgrade could not give a scene, for the report.
pub(super) enum Unplaced {
    /// More than one scene runs it without a missing choice.
    Ambiguous {
        fixture: String,
        scenes: Vec<String>,
    },
    /// Every scene stops it at a missing choice.
    Nowhere { fixture: String },
    /// The upgraded dialogue doesn't compile, so no scene could run it.
    Unchecked { fixture: String },
    /// The fixture, or a catalogue it reads, could not be loaded.
    Unreadable { fixture: String, reason: String },
}

/// The fixture files that gain a scene, and the fixtures left for the author to place.
pub(super) fn changes(
    project: &ProjectFiles,
    discovery: &ProjectDiscoveryReport,
    upgrade: &ProjectUpgrade,
) -> Result<(Vec<Change>, Vec<Unplaced>), CliError> {
    let manifest = discovery.manifest();
    let scenes = &manifest.source().manifest().scenes;
    let mut changes = Vec::new();
    let mut unplaced = Vec::new();
    if scenes.is_empty() {
        return Ok((changes, unplaced));
    }
    let (fixtures, _) = manifest.discover_fixtures();
    let mut dialogue = None;
    for fixture in fixtures.iter().map(|fixture| fixture.path()) {
        let shown = display_path(fixture.trim_prefix(&project.root));
        let unreadable = |reason: String| Unplaced::Unreadable {
            fixture: shown.clone(),
            reason,
        };
        match recite_fixture::load_fixture(fixture) {
            Ok(parsed) if parsed.scene().is_some() => continue,
            Ok(_) => {}
            Err(error) => {
                unplaced.push(unreadable(error.to_string()));
                continue;
            }
        }
        let candidates = if let [scene] = scenes.as_slice() {
            vec![scene]
        } else {
            if dialogue.is_none() {
                let schema = upgrade
                    .schema_source
                    .as_ref()
                    .map(|source| source.schema())
                    .or(project.schema.as_ref());
                dialogue = Some(compiled(&upgrade.texts.sources, schema)?);
            }
            let Some(Some(dialogue)) = &dialogue else {
                unplaced.push(Unplaced::Unchecked { fixture: shown });
                continue;
            };
            let loaded = match LoadedFixture::load(fixture) {
                Ok(loaded) => loaded,
                Err(error) => {
                    unplaced.push(unreadable(error.to_string()));
                    continue;
                }
            };
            runnable(&loaded, dialogue, scenes)?
        };
        match candidates.as_slice() {
            [scene] => changes.push(with_scene(fixture, shown, &scene.id)?),
            [] => unplaced.push(Unplaced::Nowhere { fixture: shown }),
            _ => unplaced.push(Unplaced::Ambiguous {
                fixture: shown,
                scenes: candidates.iter().map(|scene| scene.id.clone()).collect(),
            }),
        }
    }
    Ok((changes, unplaced))
}

/// The scenes where `fixture` runs without stopping at a prompt it has no choice for.
fn runnable<'a>(
    fixture: &LoadedFixture,
    dialogue: &recite_core::compiled::CompiledDialogue,
    scenes: &'a [ProjectScene],
) -> Result<Vec<&'a ProjectScene>, CliError> {
    let mut runnable = Vec::new();
    for scene in scenes {
        let run = fixture.observe(dialogue, &scene.block, COVERAGE_MAX_STEPS)?;
        let unanswered = matches!(
            run.outcome,
            RunOutcome::Failed(RunFailure::MissingChoice { .. } | RunFailure::Reply(_))
        );
        if !unanswered {
            runnable.push(scene);
        }
    }
    Ok(runnable)
}

/// The fixture at `path` with `scene` written under `[dialogue]`.
fn with_scene(path: &Path, shown: String, scene: &str) -> Result<Change, CliError> {
    let before = std::fs::read_to_string(path).map_err(|source| CliError::Read {
        path: path.to_owned(),
        source,
    })?;
    let malformed = |detail: String| CliError::Read {
        path: path.to_owned(),
        source: std::io::Error::new(std::io::ErrorKind::InvalidData, detail),
    };
    let mut document = before
        .parse::<toml_edit::DocumentMut>()
        .map_err(|error| malformed(error.to_string()))?;
    let root = document.as_table_mut();
    let headed = root
        .get("dialogue")
        .and_then(toml_edit::Item::as_table)
        .is_some_and(|table| !table.is_implicit());
    if !headed {
        place_first(root, "dialogue");
    }
    let dialogue = root
        .get_mut("dialogue")
        .and_then(toml_edit::Item::as_table_like_mut)
        .ok_or_else(|| malformed("`dialogue` is not a table".to_owned()))?;
    dialogue.insert("scene", toml_edit::value(scene));
    if let Some(table) = root
        .get_mut("dialogue")
        .and_then(toml_edit::Item::as_table_mut)
    {
        table.sort_values_by(|left, _, right, _| (right == "scene").cmp(&(left == "scene")));
    }
    Ok(Change::new(
        path.to_owned(),
        shown,
        before,
        document.to_string(),
    ))
}

/// Gives `root` a `[key]` table in the place of its first table, which hands over the comments
/// above it, as they introduce the file.
fn place_first(root: &mut toml_edit::Table, key: &str) {
    let first = root
        .iter_mut()
        .filter_map(|(_, item)| item.as_table_mut())
        .filter(|table| table.position().is_some())
        .min_by_key(|table| table.position());
    let (position, leading) = match first {
        Some(first) => {
            let leading = first
                .decor()
                .prefix()
                .and_then(toml_edit::RawString::as_str)
                .unwrap_or_default()
                .to_owned();
            first.decor_mut().set_prefix("\n");
            (first.position().map(|position| position - 1), leading)
        }
        None => (Some(-1), String::new()),
    };
    let table = root
        .entry(key)
        .or_insert_with(|| toml_edit::Item::Table(toml_edit::Table::new()));
    if let Some(table) = table.as_table_mut() {
        table.set_implicit(false);
        table.set_position(position);
        table.decor_mut().set_prefix(leading);
    }
}

/// Names each fixture left without a scene; whether there were any.
pub(super) fn report(
    unplaced: &[Unplaced],
    stderr: &mut dyn Write,
    messages: &Messages,
) -> Result<bool, CliError> {
    for fixture in unplaced {
        let line = match fixture {
            Unplaced::Ambiguous { fixture, scenes } => messages.format(
                MsgId::CliUpgradeFixtureSceneAmbiguous,
                [("fixture", fixture.clone()), ("scenes", scenes.join(", "))],
            ),
            Unplaced::Nowhere { fixture } => messages.format(
                MsgId::CliUpgradeFixtureSceneNone,
                [("fixture", fixture.clone())],
            ),
            Unplaced::Unchecked { fixture } => messages.format(
                MsgId::CliUpgradeFixtureSceneUnchecked,
                [("fixture", fixture.clone())],
            ),
            Unplaced::Unreadable { fixture, reason } => messages.format(
                MsgId::CliUpgradeFixtureUnreadable,
                [("fixture", fixture.clone()), ("reason", reason.clone())],
            ),
        };
        writeln!(stderr, "{line}")?;
    }
    Ok(!unplaced.is_empty())
}
