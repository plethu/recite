//! What `run` and `trace` play when not told: the project's scene and fixture.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use crate::args::RuntimeArgs;
use crate::error::{CliError, ProjectDefaultError};
use crate::fs::{display_path, project_fixtures, project_scenes, start_block};

/// The compiled asset, start block and fixture of one run.
pub(crate) struct RuntimeInputs {
    pub(crate) asset: PathBuf,
    pub(crate) block: String,
    pub(crate) fixture: PathBuf,
}

impl RuntimeInputs {
    /// The arguments given, each left out defaulting to the project's: the asset its scenes use,
    /// the block of the scene using that asset, and the one fixture it selects. Where the project
    /// offers several, the error lists them to pick from.
    pub(crate) fn resolve(args: &RuntimeArgs) -> Result<Self, CliError> {
        let asset = match &args.asset {
            Some(asset) => asset.clone(),
            None => project_asset()?,
        };
        let block = start_block(&asset, args.block.as_deref())?;
        let fixture = match &args.fixture {
            Some(fixture) => fixture.clone(),
            None => project_fixture(&asset)?,
        };
        Ok(Self {
            asset,
            block,
            fixture,
        })
    }
}

/// The one compiled asset the project's scenes use.
fn project_asset() -> Result<PathBuf, CliError> {
    let assets = project_scenes(ProjectDefaultError::AssetRequired)?
        .into_iter()
        .map(|scene| scene.asset)
        .collect::<BTreeSet<_>>();
    <[PathBuf; 1]>::try_from(assets.into_iter().collect::<Vec<_>>())
        .map(|[asset]| asset)
        .map_err(|assets| {
            ProjectDefaultError::SceneAmbiguous {
                assets: assets.iter().map(|asset| display_path(asset)).collect(),
            }
            .into()
        })
}

/// The one fixture the project around `asset` selects.
fn project_fixture(asset: &Path) -> Result<PathBuf, CliError> {
    <[PathBuf; 1]>::try_from(project_fixtures(asset)?)
        .map(|[fixture]| fixture)
        .map_err(|fixtures| {
            ProjectDefaultError::FixtureAmbiguous {
                fixtures: fixtures.iter().map(|path| display_path(path)).collect(),
            }
            .into()
        })
}
