//! Compiled dialogue from a `.recitec` file, a project built in memory, or a
//! project built as it was at a git revision: the inputs of save-impact
//! analysis and change reports, shared by the CLI and the language server.

mod checkout;

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use recite_compiler::authoring::{
    BuildCandidate, BuildControl, BuildEngine, BuildFailure, BuildGeneration, SnapshotGeneration,
};
use recite_config::{ProjectDiscoveryReport, discover_project};
use recite_core::Diagnostic;
use recite_core::compiled::{
    CompiledAssetDecodeError, CompiledDialogue, decode_compiled_dialogue_messagepack,
};

use crate::engine::asset_header;
use crate::preparation::{SourceCheck, prepare_discovered_with_previous};
use crate::{
    ProjectBuildEngine, ProjectBuildPreparation, ProjectBuildPreparationError, ProjectBuildRequest,
};
use checkout::RevisionCheckout;

/// A project's dialogue, built once, and every asset ID the build writes it under. A project
/// compiles all its sources together, so each scene's asset holds the same dialogue; only the
/// asset ID in its header differs.
#[derive(Clone, Debug)]
pub struct DialogueBuild {
    dialogue: CompiledDialogue,
    /// The asset ID in `dialogue`'s header first, so never empty.
    assets: Vec<String>,
}

impl DialogueBuild {
    /// A single compiled asset, written under its own asset ID.
    #[must_use]
    pub fn single(dialogue: CompiledDialogue) -> Self {
        let assets = vec![dialogue.header.asset_id.as_str().to_owned()];
        Self { dialogue, assets }
    }

    /// `dialogue`, written under each of `assets` as well as its own asset ID, as a project build
    /// writes it, such as the scene assets `watch` last published.
    #[must_use]
    pub fn new(dialogue: CompiledDialogue, mut assets: Vec<String>) -> Self {
        let own = dialogue.header.asset_id.as_str();
        assets.retain(|asset| asset != own);
        assets.insert(0, own.to_owned());
        Self { dialogue, assets }
    }

    /// The dialogue under the first of [`assets`](Self::assets).
    #[must_use]
    pub const fn dialogue(&self) -> &CompiledDialogue {
        &self.dialogue
    }

    /// Every asset ID the build writes the dialogue under, the one in its header first.
    #[must_use]
    pub fn assets(&self) -> &[String] {
        &self.assets
    }

    /// The dialogue under the first of [`assets`](Self::assets).
    #[must_use]
    pub fn into_dialogue(self) -> CompiledDialogue {
        self.dialogue
    }

    /// The first of this build's assets that `other` doesn't write, if any.
    #[must_use]
    pub fn first_asset_missing_from(&self, other: &Self) -> Option<&str> {
        let written = other.assets.iter().collect::<BTreeSet<_>>();
        self.assets
            .iter()
            .find(|asset| !written.contains(asset))
            .map(String::as_str)
    }

    /// The dialogue under the asset ID `baseline` carries, so the content fingerprints of the two
    /// differ only where their dialogue does.
    pub fn into_comparable(
        self,
        baseline: &CompiledDialogue,
    ) -> Result<CompiledDialogue, AssetError> {
        with_header(self.dialogue, baseline.header.asset_id.as_str())
    }

    /// The dialogue as the build writes it under `asset`, with that asset's header, or none when
    /// the build doesn't write `asset`.
    pub fn into_asset(self, asset: &str) -> Result<Option<CompiledDialogue>, AssetError> {
        if !self.assets.iter().any(|id| id == asset) {
            return Ok(None);
        }
        with_header(self.dialogue, asset).map(Some)
    }
}

/// The release that players' saves come from.
#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum Baseline {
    /// A shipped compiled asset file.
    Asset(PathBuf),
    /// A git revision of the project, built in a temporary checkout.
    Revision(String),
}

impl Baseline {
    /// An asset file when `spec`, resolved against `directory`, names one;
    /// otherwise a git revision.
    #[must_use]
    pub fn parse(spec: &str, directory: &Path) -> Self {
        let path = directory.join(spec);
        if path.is_file() {
            Self::Asset(path)
        } else {
            Self::Revision(spec.to_owned())
        }
    }

    /// The baseline a project's `[saves] baseline` names, with an asset path
    /// resolved against the project root.
    #[must_use]
    pub fn configured(manifest: &recite_config::ProjectManifest) -> Option<Self> {
        let spec = manifest.source().manifest().saves.baseline.as_deref()?;
        Some(Self::parse(spec, manifest.project_root()))
    }
}

/// Why compiled assets could not be produced.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum AssetError {
    #[error("failed to read {}: {source}", path.display())]
    Read {
        path: PathBuf,
        source: std::io::Error,
    },
    #[error("failed to decode compiled asset {}: {source}", path.display())]
    Decode {
        path: PathBuf,
        source: CompiledAssetDecodeError,
    },
    #[error(transparent)]
    Preparation(#[from] ProjectBuildPreparationError),
    #[error("the project has errors")]
    Rejected(RejectedBuild),
    #[error("the project build failed: {detail}")]
    Build { detail: String },
    /// A revision is built from a project, so the path must be a project directory.
    #[error("{} is not a project directory", path.display())]
    NotAProject { path: PathBuf },
    #[error("cannot build the project at `{reference}`: {detail}")]
    Revision { reference: String, detail: String },
    /// The caller's [`BuildControl`] stopped the build.
    #[error("the build was cancelled")]
    Cancelled,
}

/// A build that reported diagnostics. A baseline built from a revision keeps
/// its checkout until this is dropped, so the diagnostics' files can still be
/// read for excerpts.
#[derive(Debug)]
pub struct RejectedBuild {
    pub diagnostics: Vec<Diagnostic>,
    /// The root the diagnostics' file paths are relative to.
    pub project_root: PathBuf,
    /// The revision built, when the rejected project is a baseline.
    pub reference: Option<String>,
    _checkout: Option<tempfile::TempDir>,
}

/// The dialogue of `baseline` for the project at `project`. None when the baseline is a revision
/// whose project declares no scenes.
pub fn load_baseline_dialogue(
    project: &Path,
    baseline: &Baseline,
    control: &BuildControl,
) -> Result<Option<DialogueBuild>, AssetError> {
    match baseline {
        Baseline::Asset(path) => {
            read_compiled_asset(path).map(|dialogue| Some(DialogueBuild::single(dialogue)))
        }
        Baseline::Revision(reference) => dialogue_at_revision(project, reference, control),
    }
}

/// A compiled `.recitec` file, or a project directory's dialogue built once. None when the
/// project declares no scenes.
pub fn load_dialogue(path: &Path) -> Result<Option<DialogueBuild>, AssetError> {
    if path.is_dir() {
        let discovery = discover_project(path).map_err(ProjectBuildPreparationError::Discovery)?;
        build_dialogue(&discovery, &BuildControl::new())
    } else {
        read_compiled_asset(path).map(|dialogue| Some(DialogueBuild::single(dialogue)))
    }
}

pub fn read_compiled_asset(path: &Path) -> Result<CompiledDialogue, AssetError> {
    let bytes = std::fs::read(path).map_err(|source| AssetError::Read {
        path: path.to_owned(),
        source,
    })?;
    decode_compiled_dialogue_messagepack(&bytes).map_err(|source| AssetError::Decode {
        path: path.to_owned(),
        source,
    })
}

pub(crate) fn assets_at_revision(
    project: &Path,
    reference: &str,
    control: &BuildControl,
) -> Result<Vec<(String, CompiledDialogue)>, AssetError> {
    let checkout = RevisionCheckout::new(project, reference)?;
    let built = checkout
        .discover()
        .and_then(|discovery| build_assets(&discovery, control));
    built.map_err(|error| checkout.attach(error))
}

/// The project at `project` as it was at `reference`, built once in a temporary directory that is
/// removed afterwards. None when the project declares no scenes.
pub fn dialogue_at_revision(
    project: &Path,
    reference: &str,
    control: &BuildControl,
) -> Result<Option<DialogueBuild>, AssetError> {
    let checkout = RevisionCheckout::new(project, reference)?;
    let built = checkout
        .discover()
        .and_then(|discovery| build_dialogue(&discovery, control));
    built.map_err(|error| checkout.attach(error))
}

pub(crate) fn build_assets(
    discovery: &ProjectDiscoveryReport,
    control: &BuildControl,
) -> Result<Vec<(String, CompiledDialogue)>, AssetError> {
    let Some(request) = prepare(discovery, control, SourceCheck::BeforeBuild)? else {
        return Ok(Vec::new());
    };
    build(discovery, &request, control)?
        .iter()
        .map(|candidate| {
            let dialogue = decode(candidate)?;
            Ok((dialogue.header.asset_id.as_str().to_owned(), dialogue))
        })
        .collect()
}

/// Builds an already discovered project's dialogue once, in memory and without writing output.
/// `control` is checked between build stages. None when the project declares no scenes.
pub fn build_dialogue(
    discovery: &ProjectDiscoveryReport,
    control: &BuildControl,
) -> Result<Option<DialogueBuild>, AssetError> {
    let Some(mut request) = prepare(discovery, control, SourceCheck::ByBuild)? else {
        return Ok(None);
    };
    let assets = request
        .targets()
        .iter()
        .map(|target| target.asset_id().to_owned())
        .collect::<Vec<_>>();
    let Some(first) = assets.first() else {
        return Ok(None);
    };
    // Every source is still an input, so references across scenes are still checked.
    let selected = request.select_asset(first);
    debug_assert!(selected, "the first target is one of the request's targets");
    let dialogue = match crate::engine::dialogue(&request, control) {
        Ok(dialogue) => dialogue,
        // The sources weren't checked before the compile; preparing again checks them, so a
        // malformed project reports what a checked preparation reports.
        Err(BuildFailure::Diagnostics { diagnostics }) => {
            prepare(discovery, control, SourceCheck::BeforeBuild)?;
            return Err(rejected(discovery, diagnostics));
        }
        Err(failure) => return Err(build_failure(discovery, failure)),
    };
    checkpoint(control)?;
    Ok(dialogue.map(|dialogue| DialogueBuild { dialogue, assets }))
}

/// The build request for a discovered project, or none when it declares no scenes.
fn prepare(
    discovery: &ProjectDiscoveryReport,
    control: &BuildControl,
    check: SourceCheck,
) -> Result<Option<ProjectBuildRequest>, AssetError> {
    checkpoint(control)?;
    let preparation = prepare_discovered_with_previous(
        discovery,
        BuildGeneration::initial(),
        SnapshotGeneration::initial(),
        None,
        check,
    )?;
    let request = match preparation {
        ProjectBuildPreparation::Ready(request) => *request,
        ProjectBuildPreparation::Rejected { diagnostics } => {
            return Err(rejected(discovery, diagnostics));
        }
    };
    checkpoint(control)?;
    Ok((!request.targets().is_empty()).then_some(request))
}

fn build(
    discovery: &ProjectDiscoveryReport,
    request: &ProjectBuildRequest,
    control: &BuildControl,
) -> Result<Vec<BuildCandidate>, AssetError> {
    let mut engine = ProjectBuildEngine::new(request);
    let candidates = engine
        .build(request.build_request(), control)
        .map_err(|failure| build_failure(discovery, failure))?;
    // A cancelled engine returns the candidates it finished, not an error.
    checkpoint(control)?;
    Ok(candidates)
}

fn build_failure(discovery: &ProjectDiscoveryReport, failure: BuildFailure) -> AssetError {
    match failure {
        BuildFailure::Diagnostics { diagnostics } => rejected(discovery, diagnostics),
        failure => AssetError::Build {
            detail: failure.to_string(),
        },
    }
}

fn checkpoint(control: &BuildControl) -> Result<(), AssetError> {
    match control.cancellation() {
        Some(_) => Err(AssetError::Cancelled),
        None => Ok(()),
    }
}

fn rejected(discovery: &ProjectDiscoveryReport, diagnostics: Vec<Diagnostic>) -> AssetError {
    AssetError::Rejected(RejectedBuild {
        diagnostics,
        project_root: discovery.manifest().project_root().to_owned(),
        reference: None,
        _checkout: None,
    })
}

fn decode(candidate: &BuildCandidate) -> Result<CompiledDialogue, AssetError> {
    decode_compiled_dialogue_messagepack(candidate.bytes()).map_err(|source| AssetError::Build {
        detail: source.to_string(),
    })
}

/// `dialogue` with the header a build writes `asset` with.
fn with_header(dialogue: CompiledDialogue, asset: &str) -> Result<CompiledDialogue, AssetError> {
    if dialogue.header.asset_id.as_str() == asset {
        return Ok(dialogue);
    }
    let header = asset_header(asset, &dialogue.header.schema_fingerprint).map_err(|failure| {
        AssetError::Build {
            detail: failure.to_string(),
        }
    })?;
    let mut payload = dialogue.into_payload();
    payload.header = header;
    Ok(CompiledDialogue::new(payload))
}
