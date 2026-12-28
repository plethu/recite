//! Yarn Spinner's `.yarnproject` files, which say which scripts a project has.
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use recite_config::GlobPattern;
use serde::Deserialize;

use super::Family;
use super::inputs::slash_path;
use super::story::Translations;
use crate::error::{CliError, ImportInputError};

pub(super) struct YarnProject {
    /// Sorted.
    pub(super) files: Vec<PathBuf>,
    /// The language the scripts are written in.
    pub(super) language: Option<String>,
    pub(super) translations: Vec<Translations>,
}

/// The file's own fields.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct Wire {
    source_files: Vec<String>,
    exclude_files: Vec<String>,
    base_language: Option<String>,
    localisation: BTreeMap<String, Localisation>,
}

#[derive(Deserialize)]
struct Localisation {
    /// The string table, from the project's folder.
    strings: Option<String>,
}

impl Default for Wire {
    fn default() -> Self {
        Self {
            source_files: vec!["**/*.yarn".to_owned()],
            exclude_files: Vec::new(),
            base_language: None,
            localisation: BTreeMap::new(),
        }
    }
}

/// A pattern, and the folder its paths start from.
struct Pattern {
    folder: PathBuf,
    glob: GlobPattern,
}

impl Pattern {
    /// `source` starts from `folder`, and can lead out of it.
    fn new(folder: &Path, source: &str) -> Result<Self, String> {
        let source = source.replace('\\', "/");
        let mut folder = folder.to_owned();
        let mut rest = source.as_str();
        loop {
            if let Some(inner) = rest.strip_prefix("./") {
                rest = inner;
            } else if let Some(outer) = rest.strip_prefix("../") {
                folder.push("..");
                rest = outer;
            } else {
                break;
            }
        }
        Ok(Self {
            folder,
            glob: GlobPattern::parse(rest).map_err(|problem| format!("`{source}`: {problem}"))?,
        })
    }

    fn matches(&self, path: &Path) -> bool {
        path.strip_prefix(&self.folder)
            .ok()
            .and_then(slash_path)
            .is_some_and(|relative| self.glob.matches(&relative))
    }
}

pub(super) fn is_project(path: &Path) -> bool {
    let extension = path.extension();
    extension.is_some_and(|extension| extension.eq_ignore_ascii_case("yarnproject"))
}

impl YarnProject {
    pub(super) fn read(path: &Path) -> Result<Self, CliError> {
        let unreadable = |problem: String| ImportInputError::YarnProject {
            path: path.to_owned(),
            problem,
        };
        let text = recite_core::read_text(path).map_err(|source| CliError::Read {
            path: path.to_owned(),
            source,
        })?;
        let project = serde_json::from_str::<Wire>(&text)
            .map_err(|problem| unreadable(problem.to_string()))?;
        let folder = path.parent().unwrap_or(Path::new(""));
        let patterns = |sources: &[String]| {
            let patterns = sources.iter().map(|source| Pattern::new(folder, source));
            patterns.collect::<Result<Vec<_>, _>>().map_err(unreadable)
        };
        let excluded = patterns(&project.exclude_files)?;
        let mut files = Vec::new();
        for pattern in patterns(&project.source_files)? {
            scripts(&pattern.folder, &mut |file| {
                if pattern.matches(&file) && !excluded.iter().any(|pattern| pattern.matches(&file))
                {
                    files.push(file);
                }
            })?;
        }
        files.sort();
        files.dedup();
        if files.is_empty() {
            return Err(ImportInputError::NoStory {
                path: path.to_owned(),
            }
            .into());
        }
        let translations = project.localisation.into_iter();
        let translations = translations.filter_map(|(language, localisation)| {
            let path = folder.join(localisation.strings?.replace('\\', "/"));
            Some(Translations { language, path })
        });
        Ok(Self {
            files,
            language: project.base_language,
            translations: translations.collect(),
        })
    }
}

/// Calls `visit` with each script under `folder`, without following links to other folders.
fn scripts(folder: &Path, visit: &mut dyn FnMut(PathBuf)) -> Result<(), CliError> {
    let here = if folder.as_os_str().is_empty() {
        Path::new(".")
    } else {
        folder
    };
    let read_error = |source| CliError::ReadDir {
        path: here.to_owned(),
        source,
    };
    for entry in fs::read_dir(here).map_err(read_error)? {
        let entry = entry.map_err(read_error)?;
        let path = folder.join(entry.file_name());
        if entry.file_type().map_err(read_error)?.is_dir() {
            scripts(&path, visit)?;
        } else if Family::of_path(&path) == Some(Family::Yarn) {
            visit(path);
        }
    }
    Ok(())
}
