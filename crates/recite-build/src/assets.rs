//! Compiled assets from a `.recitec` file, a project built in memory, or a
//! project built as it was at a git revision: the inputs of save-impact
//! analysis, shared by the CLI and the language server.

use std::path::{Path, PathBuf};

use recite_compiler::authoring::{
    BuildControl, BuildEngine, BuildFailure, BuildGeneration, SnapshotGeneration,
};
use recite_config::{ProjectDiscoveryReport, discover_project};
use recite_core::Diagnostic;
use recite_core::compiled::{
    CompiledAssetDecodeError, CompiledDialogue, decode_compiled_dialogue_messagepack,
};

use crate::git;
use crate::{ProjectBuildEngine, ProjectBuildPreparation, ProjectBuildPreparationError};

/// Compiled assets keyed by asset ID, in build-target order.
pub type CompiledAssets = Vec<(String, CompiledDialogue)>;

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

/// The assets of `baseline` for the project at `project`.
pub fn load_baseline(
    project: &Path,
    baseline: &Baseline,
    control: &BuildControl,
) -> Result<CompiledAssets, AssetError> {
    match baseline {
        Baseline::Asset(path) => read_compiled_asset(path)
            .map(|dialogue| vec![(dialogue.header.asset_id.as_str().to_owned(), dialogue)]),
        Baseline::Revision(reference) => project_at_revision(project, reference, control),
    }
}

/// A compiled `.recitec` file, or every asset a project directory builds.
pub fn load_assets(path: &Path) -> Result<CompiledAssets, AssetError> {
    if path.is_dir() {
        let discovery = discover_project(path).map_err(ProjectBuildPreparationError::Discovery)?;
        build_discovered(&discovery, &BuildControl::new())
    } else {
        read_compiled_asset(path)
            .map(|dialogue| vec![(dialogue.header.asset_id.as_str().to_owned(), dialogue)])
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

/// Builds the project at `project` as it was at `reference`, in a temporary
/// directory that is removed afterwards.
pub fn project_at_revision(
    project: &Path,
    reference: &str,
    control: &BuildControl,
) -> Result<CompiledAssets, AssetError> {
    let baseline_error = |detail: String| AssetError::Revision {
        reference: reference.to_owned(),
        detail,
    };
    if !project.is_dir() {
        return Err(AssetError::NotAProject {
            path: project.to_owned(),
        });
    }
    // Project content stays inside the manifest directory, which may be above
    // the directory the caller was given.
    let discovery = discover_project(project).map_err(ProjectBuildPreparationError::Discovery)?;
    let manifest_directory = discovery.manifest().project_root().to_owned();
    let root = git::repository_at(&manifest_directory, reference).map_err(baseline_error)?;
    let project_spec = git::pathspec(&root, &manifest_directory).map_err(baseline_error)?;
    // The manifest may declare schema, settings and catalogue files under any
    // name, so the whole project directory is checked out, with its links, as
    // discovery would read it. Files are written as git streams them, so only
    // one is held in memory.
    let checkout = tempfile::tempdir().map_err(|error| baseline_error(error.to_string()))?;
    let written = git::for_each_file_at(
        &root,
        reference,
        std::slice::from_ref(&project_spec),
        |_| true,
        |file, entry| {
            let destination = checkout.path().join(file);
            if let Some(parent) = destination.parent() {
                std::fs::create_dir_all(parent).map_err(|error| error.to_string())?;
            }
            match entry {
                git::TreeEntry::File(contents) => std::fs::write(&destination, contents),
                git::TreeEntry::Link(target) => link(target, &destination),
            }
            .map_err(|error| format!("cannot write {file}: {error}"))
        },
    )
    .map_err(baseline_error)?;
    if written == 0 {
        return Err(baseline_error(
            "the project did not exist at that revision".to_owned(),
        ));
    }
    let project_root = if project_spec == "." {
        checkout.path().to_owned()
    } else {
        checkout.path().join(&project_spec)
    };
    let discovery =
        discover_project(&project_root).map_err(ProjectBuildPreparationError::Discovery)?;
    match build_discovered(&discovery, control) {
        Err(AssetError::Rejected(rejected)) => Err(AssetError::Rejected(RejectedBuild {
            reference: Some(reference.to_owned()),
            _checkout: Some(checkout),
            ..rejected
        })),
        other => other,
    }
}

#[cfg(unix)]
fn link(target: &str, destination: &Path) -> std::io::Result<()> {
    use std::os::unix::fs::symlink;
    symlink(target, destination)
}

#[cfg(windows)]
fn link(target: &str, destination: &Path) -> std::io::Result<()> {
    use std::os::windows::fs::symlink_file;
    symlink_file(target, destination)
}

/// Builds every scene asset of an already discovered project in memory,
/// without writing output. `control` is checked between build stages.
pub fn build_discovered(
    discovery: &ProjectDiscoveryReport,
    control: &BuildControl,
) -> Result<CompiledAssets, AssetError> {
    let checkpoint = || match control.cancellation() {
        Some(_) => Err(AssetError::Cancelled),
        None => Ok(()),
    };
    checkpoint()?;
    let project_root = discovery.manifest().project_root().to_owned();
    let rejected = |diagnostics: Vec<Diagnostic>| {
        AssetError::Rejected(RejectedBuild {
            diagnostics,
            project_root: project_root.clone(),
            reference: None,
            _checkout: None,
        })
    };
    let preparation = crate::prepare_discovered(
        discovery,
        BuildGeneration::initial(),
        SnapshotGeneration::initial(),
    )?;
    let request = match preparation {
        ProjectBuildPreparation::Ready(request) => *request,
        ProjectBuildPreparation::Rejected { diagnostics } => return Err(rejected(diagnostics)),
    };
    checkpoint()?;
    let mut engine = ProjectBuildEngine::new(&request);
    let candidates = match engine.build(request.build_request(), control) {
        Ok(candidates) => candidates,
        Err(BuildFailure::Diagnostics { diagnostics }) => return Err(rejected(diagnostics)),
        Err(failure) => {
            return Err(AssetError::Build {
                detail: failure.to_string(),
            });
        }
    };
    // A cancelled engine returns the candidates it finished, not an error.
    checkpoint()?;
    candidates
        .iter()
        .map(|candidate| {
            let dialogue =
                decode_compiled_dialogue_messagepack(candidate.bytes()).map_err(|source| {
                    AssetError::Build {
                        detail: source.to_string(),
                    }
                })?;
            Ok((dialogue.header.asset_id.as_str().to_owned(), dialogue))
        })
        .collect()
}
