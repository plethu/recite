//! What commands read when given no paths: the project around the working directory.

use std::fs;
use std::path::{Path, PathBuf};

use recite_config::{ProjectDiscoveryReport, discover_project};

use crate::error::{CliError, ProjectDefaultError};

/// The named paths, or with none the source roots of the project at the working directory,
/// relative to it.
pub(crate) fn paths_or_project_roots(paths: &[PathBuf]) -> Result<Vec<PathBuf>, CliError> {
    if !paths.is_empty() {
        return Ok(paths.to_vec());
    }
    let project = project_here()?;
    let cwd = current_dir_canonical()?;
    let roots = project
        .manifest()
        .roots()
        .iter()
        .map(|root| relative_to(&cwd, root.path()))
        .collect::<Vec<_>>();
    if roots.is_empty() {
        return Err(CliError::NoInputs);
    }
    Ok(roots)
}

/// The named paths, or with none the sources of the project at the working directory, relative
/// to it. Unlike the source roots, this leaves out `[discovery].excludes`.
pub(crate) fn paths_or_project_documents(paths: &[PathBuf]) -> Result<Vec<PathBuf>, CliError> {
    if !paths.is_empty() {
        return Ok(paths.to_vec());
    }
    let project = project_here()?;
    let cwd = current_dir_canonical()?;
    let documents = project
        .files()?
        .documents()
        .iter()
        .map(|document| relative_to(&cwd, document.path()))
        .collect::<Vec<_>>();
    if documents.is_empty() {
        return Err(CliError::NoInputs);
    }
    Ok(documents)
}

fn current_dir_canonical() -> Result<PathBuf, CliError> {
    std::env::current_dir()
        .and_then(fs::canonicalize)
        .map_err(CliError::Io)
}

/// `path` as reached from `base`, both canonical, so output names files as the user would type
/// them: `src/a.recite` from the project root, `a.recite` or `../other/b.recite` from `src`.
pub(crate) fn relative_to(base: &Path, path: &Path) -> PathBuf {
    let shared = base
        .components()
        .zip(path.components())
        .take_while(|(left, right)| left == right)
        .count();
    let mut relative: PathBuf = base.components().skip(shared).map(|_| "..").collect();
    relative.extend(path.components().skip(shared));
    if relative.as_os_str().is_empty() {
        relative.push(".");
    }
    relative
}

pub(super) fn project_here() -> Result<ProjectDiscoveryReport, CliError> {
    project_here_or(ProjectDefaultError::NoInputsOutsideProject)
}

/// The project around the working directory, or `missing` when there is none.
pub(crate) fn project_here_or(
    missing: ProjectDefaultError,
) -> Result<ProjectDiscoveryReport, CliError> {
    let start = std::env::current_dir().map_err(CliError::Io)?;
    discover_project(&start).map_err(|error| match error {
        recite_config::ProjectDiscoveryError::NotFound { .. } => missing.into(),
        source => CliError::ProjectDiscovery { source },
    })
}
