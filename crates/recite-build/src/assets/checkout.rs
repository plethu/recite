//! A project as it was at a git revision, written to a temporary directory to be built.

use std::path::{Component, Path, PathBuf};

use recite_config::{PROJECT_MANIFEST_FILE, ProjectDiscoveryReport, discover_project};
use recite_core::project::ProjectManifest;

use super::{AssetError, RejectedBuild};
use crate::ProjectBuildPreparationError;
use crate::git;

#[cfg(test)]
mod tests;

/// The files a build of the project reads at a revision, removed when this is dropped.
pub(super) struct RevisionCheckout {
    directory: tempfile::TempDir,
    project_root: PathBuf,
    reference: String,
}

impl RevisionCheckout {
    /// Writes the project at `project` as it was at `reference`, keeping only what a build reads:
    /// the manifest, the schema it names and the `.recite` sources. A project folder can hold a
    /// whole game, so its art, audio and other files are left out. Links are kept, since a source
    /// root may be one.
    pub(super) fn new(project: &Path, reference: &str) -> Result<Self, AssetError> {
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
        let discovery =
            discover_project(project).map_err(ProjectBuildPreparationError::Discovery)?;
        let manifest_directory = discovery.manifest().project_root().to_owned();
        let root = git::repository_at(&manifest_directory, reference).map_err(baseline_error)?;
        let project_spec = git::pathspec(&root, &manifest_directory).map_err(baseline_error)?;
        let in_project = |path: &str| repository_path(&Path::new(&project_spec).join(path));
        let manifest_path = in_project(PROJECT_MANIFEST_FILE);
        let manifest = manifest_at(&root, reference, &manifest_path).map_err(baseline_error)?;
        let schema_path = manifest
            .as_ref()
            .and_then(|manifest| manifest.project.schema.as_deref())
            .map(in_project);
        let directory = tempfile::tempdir().map_err(|error| baseline_error(error.to_string()))?;
        let declared = [Some(manifest_path), schema_path]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>();
        let is_source = |file: &str| {
            Path::new(file)
                .extension()
                .is_some_and(|extension| extension == "recite")
        };
        let wanted = git::Wanted {
            paths: &declared,
            keep: &is_source,
        };
        // Files are written as git streams them, so only one is held in memory.
        let written = git::for_each_file_at(
            &root,
            reference,
            std::slice::from_ref(&project_spec),
            &wanted,
            |file, entry| {
                let destination = directory.path().join(file);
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
        let project_root = normal(&directory.path().join(&project_spec));
        // A source root that held other files but no sources would otherwise be missing.
        for source_root in manifest
            .iter()
            .flat_map(|manifest| &manifest.discovery.source_roots)
        {
            std::fs::create_dir_all(project_root.join(source_root))
                .map_err(|error| baseline_error(error.to_string()))?;
        }
        Ok(Self {
            directory,
            project_root,
            reference: reference.to_owned(),
        })
    }

    pub(super) fn discover(&self) -> Result<ProjectDiscoveryReport, AssetError> {
        Ok(
            discover_project(&self.project_root)
                .map_err(ProjectBuildPreparationError::Discovery)?,
        )
    }

    /// Names the revision on a rejected build and keeps the checkout until the rejection is
    /// dropped, so its diagnostics' files can still be read.
    pub(super) fn attach(self, error: AssetError) -> AssetError {
        match error {
            AssetError::Rejected(rejected) => AssetError::Rejected(RejectedBuild {
                reference: Some(self.reference),
                _checkout: Some(self.directory),
                ..rejected
            }),
            other => other,
        }
    }
}

/// The manifest at `path` as it was at `reference`, or none when it doesn't parse; discovery of
/// the checkout then reports why.
fn manifest_at(
    root: &Path,
    reference: &str,
    path: &str,
) -> Result<Option<ProjectManifest>, String> {
    let files = git::files_at(root, reference, &[path.to_owned()], |_| true)?;
    Ok(files.into_iter().find_map(|(file, contents)| {
        let source = String::from_utf8(contents).ok()?;
        ProjectManifest::load_str(file, &source).manifest
    }))
}

/// `path` as a slash-separated repository path without `.` components, so a manifest's path
/// compares equal to the path git lists.
fn repository_path(path: &Path) -> String {
    path.components()
        .filter(|component| !matches!(component, Component::CurDir))
        .map(|component| component.as_os_str().to_string_lossy())
        .collect::<Vec<_>>()
        .join("/")
}

/// `path` without `.` components.
fn normal(path: &Path) -> PathBuf {
    path.components()
        .filter(|component| !matches!(component, Component::CurDir))
        .collect()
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
