//! The files an import reads, each with a source ID and a path in the new project.
//!
//! Both come from the file's path relative to the folder the inputs share, so the generated IDs
//! stay the same wherever the checkout is, and the project's `src/` mirrors the inputs' layout.
use std::collections::BTreeSet;
use std::path::{Component, Path, PathBuf};
use std::{fs, io};

use recite_config::is_excluded_source_name;
use recite_import::{ImportFile, TranslationTable, articy_dependencies, ink_includes};

use super::story::Translations;
use super::{Family, Story};
use crate::error::{CliError, ImportInputError};
use crate::fs::display_path;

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
    /// What was named to import them.
    pub(super) named: Vec<PathBuf>,
    files: Vec<Input>,
    /// The language the files are written in, if their project says.
    pub(super) language: Option<String>,
    translations: Vec<Translated>,
}

/// A file with a language's translations.
struct Translated {
    language: String,
    path: String,
    source: String,
}

impl Inputs {
    pub(super) fn read(story: &Story) -> Result<Self, CliError> {
        let cwd = std::env::current_dir()?;
        let files = read_all(&cwd, story)?;
        let absolute = files.iter().map(|file| file.absolute.clone());
        let shared = shared_folder(&absolute.collect::<Vec<_>>());
        let mut inputs: Vec<Input> = Vec::with_capacity(files.len());
        for ReadFile {
            path,
            absolute,
            source,
        } in files
        {
            let relative = absolute.trim_prefix(&shared);
            let source_id = slash_path(relative)
                .ok_or_else(|| ImportInputError::NonUtf8Path { path: path.clone() })?;
            let recite_path = source_path(relative)
                .ok_or_else(|| ImportInputError::NonUtf8Path { path: path.clone() })?;
            if let Some(earlier) = inputs.iter().find(|input| input.source_id == source_id) {
                return Err(ImportInputError::Repeated {
                    path: earlier.path.clone(),
                }
                .into());
            }
            if let Some(earlier) = inputs.iter().find(|input| input.recite_path == recite_path) {
                return Err(ImportInputError::SameDestination {
                    first: earlier.path.clone(),
                    second: path,
                    recite_path,
                }
                .into());
            }
            inputs.push(Input {
                path,
                source_id,
                recite_path,
                source,
            });
        }
        let translations = story
            .translations
            .iter()
            .map(|Translations { language, path }| {
                Ok(Translated {
                    language: language.clone(),
                    path: display_path(path),
                    source: read_text(path)?,
                })
            });
        let translations = translations.collect::<Result<_, CliError>>()?;
        Ok(Self {
            family: story.family,
            named: story.named.clone(),
            files: inputs,
            language: story.language.clone(),
            translations,
        })
    }

    pub(super) fn translations(&self) -> Vec<TranslationTable<'_>> {
        self.translations
            .iter()
            .map(|table| TranslationTable::new(&table.language, &table.path, &table.source))
            .collect()
    }

    pub(crate) fn files(&self) -> Vec<ImportFile<'_>> {
        self.files
            .iter()
            .map(|input| ImportFile::new(&input.source_id, &input.recite_path, &input.source))
            .collect()
    }

    /// The path the caller gave for the input with `source_id`.
    pub(crate) fn path_of(&self, source_id: &str) -> Option<&Path> {
        self.files
            .iter()
            .find(|input| input.source_id == source_id)
            .map(|input| input.path.as_path())
    }
}

struct ReadFile {
    path: PathBuf,
    absolute: PathBuf,
    source: String,
}

fn read_text(path: &Path) -> Result<String, CliError> {
    recite_core::read_text(path).map_err(|source| CliError::Read {
        path: path.to_owned(),
        source,
    })
}

/// Reads the files of `story`, then any that those include.
fn read_all(cwd: &Path, story: &Story) -> Result<Vec<ReadFile>, CliError> {
    let read = |path: PathBuf| {
        Ok::<_, CliError>(ReadFile {
            absolute: lexical(&cwd.join(&path)),
            source: read_text(&path)?,
            path,
        })
    };
    let files = story.files.iter().cloned().map(read);
    let mut files = files.collect::<Result<Vec<_>, _>>()?;
    if story.family == Family::Articy {
        let Some(manifest) = files.first() else {
            return Ok(files);
        };
        let dependencies = articy_files(manifest, read)?;
        files.extend(dependencies);
        return Ok(files);
    }
    if story.family != Family::Ink {
        return Ok(files);
    }
    let folders = files.iter().filter_map(|file| file.path.parent());
    let folders = folders.map(Path::to_owned).collect::<BTreeSet<_>>();
    let mut index = 0;
    while let Some(file) = files.get(index) {
        // Ink finds these from the folder of the file that the story starts in.
        let beside = file.path.parent().map(Path::to_owned);
        for name in ink_includes(&file.source) {
            let mut paths = folders
                .iter()
                .chain(&beside)
                .map(|folder| folder.join(&name));
            let Some(path) = paths.find(|path| path.is_file()) else {
                continue;
            };
            let absolute = lexical(&cwd.join(&path));
            if !files.iter().any(|file| file.absolute == absolute) {
                files.push(read(path)?);
            }
        }
        index += 1;
    }
    Ok(files)
}

fn articy_files(
    manifest: &ReadFile,
    read: impl Fn(PathBuf) -> Result<ReadFile, CliError>,
) -> Result<Vec<ReadFile>, CliError> {
    // Let the importer report malformed manifests and missing dependencies with their provenance.
    let Ok(names) = articy_dependencies(&manifest.source) else {
        return Ok(Vec::new());
    };
    let folder = manifest.path.parent().unwrap_or_else(|| Path::new(""));
    let mut dependencies = Vec::with_capacity(names.len());
    for name in names {
        if manifest
            .path
            .file_name()
            .and_then(|file| file.to_str())
            .is_some_and(|file| file.eq_ignore_ascii_case(&name))
        {
            continue;
        }
        let path = folder.join(name);
        let metadata = match fs::symlink_metadata(&path) {
            Ok(metadata) => metadata,
            Err(error) if error.kind() == io::ErrorKind::NotFound => continue,
            Err(source) => return Err(CliError::Read { path, source }),
        };
        if !metadata.is_file() {
            return Err(CliError::Read {
                path,
                source: io::Error::new(
                    io::ErrorKind::InvalidInput,
                    "articy manifest dependencies must be regular files, without symlinks",
                ),
            });
        }
        dependencies.push(read(path)?);
    }
    Ok(dependencies)
}

/// What to call a project made from `paths`: one file's name without its extension, or the name
/// of the folder several files share.
pub(crate) fn project_name(paths: &[PathBuf]) -> Option<String> {
    let name = match paths {
        [] => None,
        [path] if path.is_dir() => {
            let folder = lexical(&std::env::current_dir().ok()?.join(path));
            return folder
                .file_name()
                .map(|name| name.to_string_lossy().into_owned());
        }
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

// Explicit inputs and project globs can name files that normal Recite discovery skips.
fn source_path(relative: &Path) -> Option<String> {
    let mut path = SOURCE_FOLDER.to_owned();
    for component in relative.with_extension("recite").components() {
        let name = component.as_os_str().to_str()?;
        path.push('/');
        if is_excluded_source_name(name) {
            path.push('_');
        }
        path.push_str(name);
    }
    Some(path)
}

pub(super) fn slash_path(path: &Path) -> Option<String> {
    let parts = path
        .components()
        .map(|component| component.as_os_str().to_str())
        .collect::<Option<Vec<_>>>()?;
    Some(parts.join("/"))
}

#[cfg(test)]
mod tests;
