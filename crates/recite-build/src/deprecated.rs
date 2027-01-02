//! Per-asset build functions, kept until 0.4.0 removes them in favour of [`DialogueBuild`](crate::DialogueBuild).

use std::path::Path;

use recite_compiler::authoring::BuildControl;
use recite_config::{ProjectDiscoveryReport, discover_project};
use recite_core::compiled::CompiledDialogue;

use crate::ProjectBuildPreparationError;
use crate::assets::{
    AssetError, Baseline, assets_at_revision, build_assets, materialize_compiled_asset,
};

/// Compiled assets keyed by asset ID, in build-target order.
#[deprecated(
    since = "0.3.2",
    note = "every asset of a build holds the same dialogue; use `DialogueBuild`. Removed in 0.4.0"
)]
pub type CompiledAssets = Vec<(String, CompiledDialogue)>;

/// The assets of `baseline` for the project at `project`.
#[deprecated(
    since = "0.3.2",
    note = "every asset holds the same dialogue; use `load_baseline_dialogue`. Removed in 0.4.0"
)]
pub fn load_baseline(
    project: &Path,
    baseline: &Baseline,
    control: &BuildControl,
) -> Result<Vec<(String, CompiledDialogue)>, AssetError> {
    match baseline {
        Baseline::Asset(path) => materialize_compiled_asset(path)
            .map(|dialogue| vec![(dialogue.header.asset_id.as_str().to_owned(), dialogue)]),
        Baseline::Revision(reference) => assets_at_revision(project, reference, control),
    }
}

/// A compiled `.recitec` file, or every asset a project directory builds.
#[deprecated(
    since = "0.3.2",
    note = "every asset holds the same dialogue; use `load_dialogue`. Removed in 0.4.0"
)]
pub fn load_assets(path: &Path) -> Result<Vec<(String, CompiledDialogue)>, AssetError> {
    if path.is_dir() {
        let discovery = discover_project(path).map_err(ProjectBuildPreparationError::Discovery)?;
        build_assets(&discovery, &BuildControl::new())
    } else {
        materialize_compiled_asset(path)
            .map(|dialogue| vec![(dialogue.header.asset_id.as_str().to_owned(), dialogue)])
    }
}

/// Builds the project at `project` as it was at `reference`, in a temporary
/// directory that is removed afterwards.
#[deprecated(
    since = "0.3.2",
    note = "every asset holds the same dialogue; use `dialogue_at_revision`. Removed in 0.4.0"
)]
pub fn project_at_revision(
    project: &Path,
    reference: &str,
    control: &BuildControl,
) -> Result<Vec<(String, CompiledDialogue)>, AssetError> {
    assets_at_revision(project, reference, control)
}

/// Builds every scene asset of an already discovered project in memory,
/// without writing output. `control` is checked between build stages.
#[deprecated(
    since = "0.3.2",
    note = "every asset holds the same dialogue; use `build_dialogue`. Removed in 0.4.0"
)]
pub fn build_discovered(
    discovery: &ProjectDiscoveryReport,
    control: &BuildControl,
) -> Result<Vec<(String, CompiledDialogue)>, AssetError> {
    build_assets(discovery, control)
}
