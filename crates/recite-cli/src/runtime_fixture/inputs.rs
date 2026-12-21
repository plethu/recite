//! What `run` and `trace` play when not told: the project's scene and fixture.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use recite_runtime::DialogueError;

use crate::args::RuntimeArgs;
use crate::error::{CliError, ProjectDefaultError};
use crate::fs::{display_path, named_scene, project_fixtures, project_scenes, start_block};
use crate::i18n::{Messages, MsgId};

/// The compiled asset, start block and fixture of one run.
pub(crate) struct RuntimeInputs {
    pub(crate) asset: PathBuf,
    pub(crate) block: String,
    pub(crate) fixture: PathBuf,
}

impl RuntimeInputs {
    /// The arguments given, each left out defaulting to the project's: the asset and block of the
    /// scene the fixture names, otherwise the asset the project's scenes use and the block of the
    /// scene using that asset, and the one fixture the project selects. Where the project offers
    /// several, the error lists them to pick from.
    pub(crate) fn resolve(args: &RuntimeArgs) -> Result<Self, CliError> {
        let needs_scene = args.asset.is_none() || args.block.is_none();
        let mut named = match &args.fixture {
            Some(fixture) if needs_scene => named_scene(fixture)?,
            _ => None,
        };
        let asset = match (&args.asset, &named) {
            (Some(asset), _) => asset.clone(),
            (None, Some(scene)) => scene.asset.clone(),
            (None, None) => project_asset()?,
        };
        let fixture = match &args.fixture {
            Some(fixture) => fixture.clone(),
            None => {
                let fixture = project_fixture(&asset)?;
                if needs_scene {
                    named = named_scene(&fixture)?;
                }
                fixture
            }
        };
        // A scene's block belongs to its own asset, so an explicit asset of another scene starts
        // at that asset's own block.
        let block = match (&args.block, named) {
            (Some(block), _) => block.clone(),
            (None, Some(scene)) if same_file(&scene.asset, &asset) => scene.block,
            (None, _) => start_block(&asset, None)?,
        };
        Ok(Self {
            asset,
            block,
            fixture,
        })
    }
}

/// How to repair a fixture that left the run short of an answer. `play` finds the scene by the
/// name the fixture gives it, so a fixture that names none gets no hint.
pub(crate) fn recording_hint(
    args: &RuntimeArgs,
    error: &CliError,
    messages: &Messages,
) -> Option<String> {
    let unanswered = matches!(
        error,
        CliError::FixtureSupply(_)
            | CliError::Runtime(DialogueError::ConditionEvaluationFailed { .. })
    );
    if !unanswered {
        return None;
    }
    let fixture = RuntimeInputs::resolve(args).ok()?.fixture;
    recite_fixture::load_fixture(&fixture).ok()?.scene()?;
    Some(messages.format(
        MsgId::CliFixtureRecordHint,
        [("fixture", display_path(&fixture))],
    ))
}

/// Whether two paths name one file, which may not be built yet.
fn same_file(left: &Path, right: &Path) -> bool {
    let key = |path: &Path| {
        std::fs::canonicalize(path)
            .or_else(|_| std::path::absolute(path))
            .ok()
    };
    left == right || key(left) == key(right)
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
