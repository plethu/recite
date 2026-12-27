//! The files an import reads, each with a source ID and a path in the new project.
//!
//! Both come from the file's path relative to the folder the inputs share, so the generated IDs
//! stay the same wherever the checkout is, and the project's `src/` mirrors the inputs' layout.
use std::path::{Component, Path, PathBuf};

use recite_import::ImportFile;

use super::Family;
use crate::error::{CliError, ImportInputError};

/// The folder generated sources go in, relative to the project root.
const SOURCE_FOLDER: &str = "src";

struct Input {
    /// The path as the caller gave it.
    path: PathBuf,
    source_id: String,
    recite_path: String,
    source: String,
}

pub(crate) struct Inputs {
    pub(super) family: Family,
    files: Vec<Input>,
}

impl Inputs {
    pub(crate) fn read(paths: &[PathBuf], family: Family) -> Result<Self, CliError> {
        let cwd = std::env::current_dir()?;
        let absolute = paths
            .iter()
            .map(|path| lexical(&cwd.join(path)))
            .collect::<Vec<_>>();
        let shared = shared_folder(&absolute);
        let mut inputs: Vec<Input> = Vec::with_capacity(paths.len());
        for (path, absolute) in paths.iter().zip(&absolute) {
            let relative = absolute.trim_prefix(&shared);
            let source_id = slash_path(relative)
                .ok_or_else(|| ImportInputError::NonUtf8Path { path: path.clone() })?;
            let recite_path = format!(
                "{SOURCE_FOLDER}/{}",
                slash_path(&relative.with_extension("recite")).unwrap_or_default()
            );
            if let Some(earlier) = inputs.iter().find(|input| input.source_id == source_id) {
                return Err(ImportInputError::Repeated {
                    path: earlier.path.clone(),
                }
                .into());
            }
            if let Some(earlier) = inputs.iter().find(|input| input.recite_path == recite_path) {
                return Err(ImportInputError::SameDestination {
                    first: earlier.path.clone(),
                    second: path.clone(),
                    recite_path,
                }
                .into());
            }
            let source = recite_core::read_text(path).map_err(|source| CliError::Read {
                path: path.clone(),
                source,
            })?;
            inputs.push(Input {
                path: path.clone(),
                source_id,
                recite_path,
                source,
            });
        }
        Ok(Self {
            family,
            files: inputs,
        })
    }

    pub(crate) fn files(&self) -> Vec<ImportFile<'_>> {
        self.files
            .iter()
            .map(|input| ImportFile::new(&input.source_id, &input.recite_path, &input.source))
            .collect()
    }

    pub(super) fn paths(&self) -> impl Iterator<Item = &Path> {
        self.files.iter().map(|input| input.path.as_path())
    }

    /// The path the caller gave for the input with `source_id`.
    pub(crate) fn path_of(&self, source_id: &str) -> Option<&Path> {
        self.files
            .iter()
            .find(|input| input.source_id == source_id)
            .map(|input| input.path.as_path())
    }
}

/// What to call a project made from `paths`: one file's name without its extension, or the name
/// of the folder several files share.
pub(crate) fn project_name(paths: &[PathBuf]) -> Option<String> {
    let name = match paths {
        [] => None,
        [path] => path.file_stem(),
        _ => {
            let cwd = std::env::current_dir().ok()?;
            let absolute = paths
                .iter()
                .map(|path| lexical(&cwd.join(path)))
                .collect::<Vec<_>>();
            return shared_folder(&absolute)
                .file_name()
                .map(|name| name.to_string_lossy().into_owned());
        }
    };
    name.map(|name| name.to_string_lossy().into_owned())
}

/// Resolves `.` and `..` without touching the filesystem, so a symlinked folder keeps the name
/// it was given.
fn lexical(path: &Path) -> PathBuf {
    let mut resolved = PathBuf::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                resolved.pop();
            }
            other => resolved.push(other),
        }
    }
    resolved
}

fn shared_folder(paths: &[PathBuf]) -> PathBuf {
    let mut shared = paths
        .first()
        .and_then(|path| path.parent())
        .map(Path::to_path_buf)
        .unwrap_or_default();
    for path in paths.iter().skip(1) {
        while !path.starts_with(&shared) && shared.pop() {}
    }
    shared
}

fn slash_path(path: &Path) -> Option<String> {
    let parts = path
        .components()
        .map(|component| component.as_os_str().to_str())
        .collect::<Option<Vec<_>>>()?;
    Some(parts.join("/"))
}

#[cfg(test)]
mod tests;
