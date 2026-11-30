//! Compiled assets to compare: a compiled file, a project built in memory, or
//! a project built as it was at a git revision.

use std::io::Write;
use std::path::Path;

use recite_build::{ProjectBuildEngine, ProjectBuildPreparation, ProjectBuildPreparationError};
use recite_compiler::authoring::{
    BuildControl, BuildEngine, BuildFailure, BuildGeneration, SnapshotGeneration,
};
use recite_config::{ProjectDiscoveryReport, discover_project};
use recite_core::compiled::{CompiledDialogue, decode_compiled_dialogue_messagepack};

use crate::diagnostics::report_diagnostics_in;
use crate::error::{CliError, SaveError};
use crate::git;
use crate::i18n::{Messages, MsgId};

/// Compiled assets keyed by asset ID, in build-target order.
pub(crate) type Assets = Vec<(String, CompiledDialogue)>;

/// A compiled `.recitec` file, or every asset a project directory builds.
pub(crate) fn load(
    path: &Path,
    stderr: &mut dyn Write,
    messages: &Messages,
) -> Result<Assets, CliError> {
    if path.is_dir() {
        build_project(path, stderr, messages)
    } else {
        compiled_file(path)
            .map(|dialogue| vec![(dialogue.header.asset_id.as_str().to_owned(), dialogue)])
    }
}

pub(crate) fn compiled_file(path: &Path) -> Result<CompiledDialogue, CliError> {
    crate::runtime_fixture::load_compiled_asset(path)
}

/// Builds the project at `project` as it was at `reference`, in a temporary
/// directory that is removed afterwards.
pub(crate) fn project_at_revision(
    project: &Path,
    reference: &str,
    stderr: &mut dyn Write,
    messages: &Messages,
) -> Result<Assets, CliError> {
    let baseline_error = |detail: String| SaveError::Baseline {
        reference: reference.to_owned(),
        detail,
    };
    if !project.is_dir() {
        return Err(SaveError::SinceNeedsProject {
            candidate: crate::fs::display_path(project),
        }
        .into());
    }
    // Project content stays inside the manifest directory, which may be above
    // the directory the command was given.
    let discovery =
        discover_project(project).map_err(|source| CliError::ProjectDiscovery { source })?;
    let manifest_directory = discovery.manifest().project_root().to_owned();
    let root = git::repository_at(&manifest_directory, reference).map_err(baseline_error)?;
    let project_spec = git::pathspec(&root, &manifest_directory).map_err(baseline_error)?;
    // The manifest may declare schema, settings and catalogue files under any
    // name, so the whole project directory is checked out, with its links, as
    // discovery would read it. Files are written as git streams them, so only
    // one is held in memory.
    let checkout = tempfile::tempdir().map_err(CliError::Io)?;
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
        return Err(baseline_error("the project did not exist at that revision".to_owned()).into());
    }
    let project_root = if project_spec == "." {
        checkout.path().to_owned()
    } else {
        checkout.path().join(&project_spec)
    };
    match build_project(&project_root, stderr, messages) {
        // A release may hold content this compiler rejects; say whose
        // diagnostics these are and how to compare against the shipped asset.
        Err(CliError::Diagnostics) => {
            writeln!(
                stderr,
                "{}",
                messages.format(
                    MsgId::CliSaveBaselineDiagnostics,
                    [("reference", reference.to_owned())]
                )
            )
            .map_err(CliError::Io)?;
            Err(CliError::Diagnostics)
        }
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

/// Builds every scene asset of a project in memory without writing output.
fn build_project(
    root: &Path,
    stderr: &mut dyn Write,
    messages: &Messages,
) -> Result<Assets, CliError> {
    let discovery =
        discover_project(root).map_err(|source| CliError::ProjectDiscovery { source })?;
    build_discovered(discovery, stderr, messages)
}

/// Builds every scene asset of an already discovered project in memory.
pub(crate) fn build_discovered(
    discovery: ProjectDiscoveryReport,
    stderr: &mut dyn Write,
    messages: &Messages,
) -> Result<Assets, CliError> {
    // Diagnostic excerpts come from this project's files, which for a
    // baseline are a checkout rather than the working tree.
    let project_root = discovery.manifest().project_root().to_owned();
    let preparation = recite_build::prepare_discovered(
        discovery,
        BuildGeneration::initial(),
        SnapshotGeneration::initial(),
    )
    .map_err(preparation_error)?;
    let request = match preparation {
        ProjectBuildPreparation::Ready(request) => *request,
        ProjectBuildPreparation::Rejected { diagnostics } => {
            report_diagnostics_in(stderr, messages, diagnostics.iter(), Some(&project_root))?;
            return Err(CliError::Diagnostics);
        }
        _ => {
            return Err(SaveError::Build {
                detail: "project preparation returned an unknown outcome".to_owned(),
            }
            .into());
        }
    };
    let mut engine = ProjectBuildEngine::new(&request);
    let candidates = match engine.build(request.build_request(), &BuildControl::new()) {
        Ok(candidates) => candidates,
        Err(BuildFailure::Diagnostics { diagnostics }) => {
            report_diagnostics_in(stderr, messages, diagnostics.iter(), Some(&project_root))?;
            return Err(CliError::Diagnostics);
        }
        Err(failure) => {
            return Err(SaveError::Build {
                detail: failure.to_string(),
            }
            .into());
        }
    };
    candidates
        .iter()
        .map(|candidate| {
            let dialogue =
                decode_compiled_dialogue_messagepack(candidate.bytes()).map_err(|source| {
                    SaveError::Build {
                        detail: source.to_string(),
                    }
                })?;
            Ok((dialogue.header.asset_id.as_str().to_owned(), dialogue))
        })
        .collect()
}

fn preparation_error(error: ProjectBuildPreparationError) -> CliError {
    match error {
        ProjectBuildPreparationError::Discovery(source) => CliError::ProjectDiscovery { source },
        ProjectBuildPreparationError::NoInputs => CliError::NoInputs,
        other => SaveError::Build {
            detail: other.to_string(),
        }
        .into(),
    }
}
