//! Yarn Spinner's `.yarnproject` files, which say which scripts a project has.
use std::fs;
use std::path::{Path, PathBuf};

use recite_config::GlobPattern;
use serde::Deserialize;

use super::Family;
use super::inputs::slash_path;
use crate::error::{CliError, ImportInputError};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct YarnProject {
    source_files: Vec<String>,
    exclude_files: Vec<String>,
}

impl Default for YarnProject {
    fn default() -> Self {
        Self {
            source_files: vec!["**/*.yarn".to_owned()],
            exclude_files: Vec::new(),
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

/// The scripts in the project at `path`, sorted.
pub(super) fn files(path: &Path) -> Result<Vec<PathBuf>, CliError> {
    let unreadable = |problem: String| ImportInputError::YarnProject {
        path: path.to_owned(),
        problem,
    };
    let text = recite_core::read_text(path).map_err(|source| CliError::Read {
        path: path.to_owned(),
        source,
    })?;
    let project = serde_json::from_str::<YarnProject>(&text)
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
            if pattern.matches(&file) && !excluded.iter().any(|pattern| pattern.matches(&file)) {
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
    Ok(files)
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
