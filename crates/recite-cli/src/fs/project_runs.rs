//! What commands that play dialogue take from the project when not given it: the scenes'
//! compiled assets and start blocks, and the fixtures `[discovery].fixtures` selects.

use std::path::{Path, PathBuf};

use recite_config::{ProjectDiscoveryError, discover_project};

use super::here::project_here_or;
use super::paths::resolve_project_path;
use crate::error::{CliError, ProjectDefaultError};

/// A project scene's compiled asset and the block it starts at.
#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(crate) struct Scene {
    pub(crate) asset: PathBuf,
    pub(crate) block: String,
}

/// The scenes of the project here, sorted and without repeats, with assets named relative to
/// the working directory when they are under it. `missing` when there is no project or it
/// declares no scenes.
pub(crate) fn project_scenes(missing: ProjectDefaultError) -> Result<Vec<Scene>, CliError> {
    let project = project_here_or(missing.clone())?;
    let manifest = project.manifest();
    let here = working_directory();
    let mut scenes = manifest
        .source()
        .manifest()
        .scenes
        .iter()
        .map(|scene| Scene {
            asset: under(
                here.as_deref(),
                &resolve_project_path(manifest.project_root(), &scene.asset),
            ),
            block: scene.block.clone(),
        })
        .collect::<Vec<_>>();
    scenes.sort();
    scenes.dedup();
    if scenes.is_empty() {
        return Err(missing.into());
    }
    Ok(scenes)
}

/// The fixtures `[discovery].fixtures` selects in the project around `asset`, named relative to
/// the working directory when they are under it. `FixturesRequired` when it selects none.
pub(crate) fn project_fixtures(asset: &Path) -> Result<Vec<PathBuf>, CliError> {
    let start = asset
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let project = match discover_project(start) {
        Ok(project) => project,
        Err(ProjectDiscoveryError::NotFound { .. }) => {
            return Err(ProjectDefaultError::FixturesRequired.into());
        }
        Err(source) => return Err(CliError::ProjectDiscovery { source }),
    };
    let (fixtures, _) = project.manifest().discover_fixtures();
    if fixtures.is_empty() {
        return Err(ProjectDefaultError::FixturesRequired.into());
    }
    let here = working_directory();
    Ok(fixtures
        .iter()
        .map(|fixture| under(here.as_deref(), fixture.path()))
        .collect())
}

fn working_directory() -> Option<PathBuf> {
    std::env::current_dir().and_then(std::fs::canonicalize).ok()
}

/// `path` relative to `here` when it is under it, else as it is.
fn under(here: Option<&Path>, path: &Path) -> PathBuf {
    here.and_then(|here| path.strip_prefix(here).ok())
        .unwrap_or(path)
        .to_owned()
}
