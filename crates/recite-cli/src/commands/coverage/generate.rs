//! `coverage --generate-missing`: fixtures for what a scene's own fixtures don't reach.

use std::collections::BTreeSet;
use std::io::Write;
use std::path::{Path, PathBuf};

use recite_compiler::authoring::{CoverageReport, CoverageState, CoverageUnit, ScenePaths};
use recite_config::ProjectManifest;
use recite_fixture::StarterFixture;

use super::report::{key_text, kind_text};
use crate::error::{CliError, ProjectDefaultError};
use crate::fs::{Scene, display_path, write_new};
use crate::i18n::{Messages, MsgId};

/// What one scene's fixtures miss, sorted by whether a fixture can reach it.
pub(super) struct Missing {
    scene: Scene,
    starters: Vec<StarterFixture>,
    stuck: Vec<CoverageUnit>,
}

impl Missing {
    pub(super) fn new(
        scene: &Scene,
        starters: Vec<StarterFixture>,
        paths: &ScenePaths<'_>,
        report: &CoverageReport,
    ) -> Self {
        let reached = starters
            .iter()
            .flat_map(|starter| &starter.reaches)
            .collect::<BTreeSet<_>>();
        let stuck = report
            .items()
            .iter()
            .filter(|item| item.state != CoverageState::Visited)
            .map(|item| &item.unit)
            .filter(|unit| paths.reaches(unit) && !reached.contains(unit))
            .cloned()
            .collect();
        Self {
            scene: scene.clone(),
            starters,
            stuck,
        }
    }
}

pub(super) fn write(
    manifest: &ProjectManifest,
    scenes: &[Missing],
    stderr: &mut dyn Write,
    messages: &Messages,
) -> Result<(), CliError> {
    writeln!(stderr)?;
    if scenes
        .iter()
        .all(|missing| missing.starters.is_empty() && missing.stuck.is_empty())
    {
        writeln!(stderr, "{}", messages.text(MsgId::CliCoverageStarterNone))?;
    }
    for missing in scenes {
        for starter in &missing.starters {
            let Some(target) = starter.target() else {
                continue;
            };
            let (key, path) = unused(manifest, &missing.scene, target)?;
            write_new(&path, starter.document.to_string().as_bytes())?;
            let wrote = messages.format(
                MsgId::CliCoverageStarter,
                [
                    ("fixture", key),
                    ("kind", kind_text(messages, target)),
                    ("key", key_text(target)),
                ],
            );
            writeln!(stderr, "{wrote}")?;
        }
    }
    for unit in scenes.iter().flat_map(|missing| &missing.stuck) {
        let stuck = messages.format(
            MsgId::CliCoverageStarterStuck,
            [("kind", kind_text(messages, unit)), ("key", key_text(unit))],
        );
        writeln!(stderr, "{stuck}")?;
    }
    Ok(())
}

/// The key and path of a fixture that doesn't exist yet and that the project would run.
fn unused(
    manifest: &ProjectManifest,
    scene: &Scene,
    target: &CoverageUnit,
) -> Result<(String, PathBuf), CliError> {
    let stem = stem(scene, target);
    let mut folders = manifest.fixture_folders();
    if folders.is_empty() {
        folders.push("tests".to_owned());
    }
    let paths = folders
        .iter()
        .map(|folder| free(&manifest.project_root().join(folder), &stem))
        .collect::<Vec<_>>();
    paths
        .iter()
        .find_map(|path| Some((manifest.fixture_key(path)?, path.clone())))
        .ok_or_else(|| {
            ProjectDefaultError::CoverageFixturePattern {
                fixture: display_path(paths[0].trim_prefix(manifest.project_root())),
            }
            .into()
        })
}

fn free(folder: &Path, stem: &str) -> PathBuf {
    let mut path = folder.join(format!("{stem}.toml"));
    let mut number = 2;
    while path.exists() {
        path = folder.join(format!("{stem}-{number}.toml"));
        number += 1;
    }
    path
}

/// `<scene>-<what it reaches>`, or only what it reaches when that starts with the scene's name.
fn stem(scene: &Scene, target: &CoverageUnit) -> String {
    let scene = scene.ids.first().unwrap_or(&scene.block);
    let target = match target {
        CoverageUnit::Arm(key) => {
            let (location, arm) = key.as_str().rsplit_once('#').unwrap_or((key.as_str(), ""));
            let line = location.rsplit(':').nth(1).unwrap_or_default();
            let arm = if arm == "_" { "other" } else { arm };
            format!("line-{line}-{arm}")
        }
        named => named.key().to_owned(),
    };
    let stem = if target.starts_with(scene.as_str()) {
        target
    } else {
        format!("{scene}-{target}")
    };
    stem.chars()
        .map(|character| {
            if character.is_alphanumeric() || matches!(character, '-' | '_') {
                character
            } else {
                '-'
            }
        })
        .collect()
}
