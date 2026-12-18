//! Compiled dialogue for CLI commands, with build diagnostics reported to stderr.

use std::io::Write;
use std::path::Path;

use recite_build::{AssetError, Baseline, ProjectBuildPreparationError};
use recite_compiler::authoring::BuildControl;
use recite_config::ProjectDiscoveryReport;

use crate::diagnostics::report_diagnostics_in;
use crate::error::{CliError, SaveError};
use crate::i18n::{Messages, MsgId};

pub(crate) use recite_build::DialogueBuild;

/// A compiled `.recitec` file, or a project directory's dialogue built once. None when the
/// project declares no scenes.
pub(crate) fn load(
    path: &Path,
    stderr: &mut dyn Write,
    messages: &Messages,
) -> Result<Option<DialogueBuild>, CliError> {
    recite_build::load_dialogue(path).map_err(|error| reported(error, stderr, messages))
}

/// The dialogue of `baseline` for the project at `project`.
pub(crate) fn baseline(
    project: &Path,
    baseline: &Baseline,
    stderr: &mut dyn Write,
    messages: &Messages,
) -> Result<Option<DialogueBuild>, CliError> {
    recite_build::load_baseline_dialogue(project, baseline, &BuildControl::new())
        .map_err(|error| reported(error, stderr, messages))
}

/// The dialogue of `baseline` for the project at `project`, built on another thread while
/// `candidate` builds on this one: the two builds share nothing. Neither result is reported, so
/// each caller keeps its own order; pass each to [`reported`].
pub(crate) fn baseline_beside<C>(
    project: &Path,
    baseline: &Baseline,
    candidate: impl FnOnce() -> Result<C, AssetError>,
) -> (
    Result<Option<DialogueBuild>, AssetError>,
    Result<C, AssetError>,
) {
    std::thread::scope(|scope| {
        let built = scope.spawn(|| {
            recite_build::load_baseline_dialogue(project, baseline, &BuildControl::new())
        });
        let candidate = candidate();
        let baseline = built
            .join()
            .unwrap_or_else(|panic| std::panic::resume_unwind(panic));
        (baseline, candidate)
    })
}

/// The `[saves] baseline` of the candidate project, when no option names one.
pub(crate) fn configured_baseline(candidate: &Path) -> Result<Baseline, CliError> {
    let missing = || SaveError::NoBaseline {
        candidate: crate::fs::display_path(candidate),
    };
    if !candidate.is_dir() {
        return Err(missing().into());
    }
    let discovery = recite_config::discover_project(candidate)
        .map_err(|source| CliError::ProjectDiscovery { source })?;
    Baseline::configured(discovery.manifest()).ok_or_else(|| missing().into())
}

/// Builds an already discovered project's dialogue once, in memory. None when the project
/// declares no scenes.
pub(crate) fn build(
    discovery: &ProjectDiscoveryReport,
    stderr: &mut dyn Write,
    messages: &Messages,
) -> Result<Option<DialogueBuild>, CliError> {
    recite_build::build_dialogue(discovery, &BuildControl::new())
        .map_err(|error| reported(error, stderr, messages))
}

/// Reports a rejected build's diagnostics, then converts the error.
pub(crate) fn reported(error: AssetError, stderr: &mut dyn Write, messages: &Messages) -> CliError {
    let AssetError::Rejected(rejected) = error else {
        return error.into();
    };
    // Diagnostic excerpts come from the rejected project's files, which for a
    // baseline are a checkout rather than the working tree.
    if let Err(error) = report_diagnostics_in(
        stderr,
        messages,
        rejected.diagnostics.iter(),
        Some(&rejected.project_root),
    ) {
        return error;
    }
    // A release may hold content this compiler rejects; say whose diagnostics
    // these are and how to compare against the shipped asset.
    if let Some(reference) = &rejected.reference
        && let Err(error) = writeln!(
            stderr,
            "{}",
            messages.format(
                MsgId::CliSaveBaselineDiagnostics,
                [("reference", reference.clone())]
            )
        )
    {
        return CliError::Io(error);
    }
    CliError::Diagnostics
}

impl From<AssetError> for CliError {
    fn from(error: AssetError) -> Self {
        match error {
            AssetError::Read { path, source } => Self::Read { path, source },
            AssetError::Decode { path, source } => Self::DecodeAsset { path, source },
            AssetError::Preparation(ProjectBuildPreparationError::Discovery(source)) => {
                Self::ProjectDiscovery { source }
            }
            AssetError::Preparation(ProjectBuildPreparationError::NoInputs) => Self::NoInputs,
            AssetError::Rejected(_) => Self::Diagnostics,
            AssetError::NotAProject { path } => SaveError::SinceNeedsProject {
                candidate: crate::fs::display_path(&path),
            }
            .into(),
            AssetError::Revision { reference, detail } => {
                SaveError::Baseline { reference, detail }.into()
            }
            AssetError::Build { detail } => SaveError::Build { detail }.into(),
            other => SaveError::Build {
                detail: other.to_string(),
            }
            .into(),
        }
    }
}
