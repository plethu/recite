//! The files of a story, from the files and folders that someone names.
use std::fs;
use std::path::{Path, PathBuf};

use super::discover::{Group, discover};
use super::{Family, convert, yarn_project};
use crate::error::{CliError, ImportInputError};

pub(crate) struct Story {
    pub(super) family: Family,
    /// What was named, for writing the same command again.
    pub(super) named: Vec<PathBuf>,
    /// The file the story starts in comes first.
    pub(super) files: Vec<PathBuf>,
}

impl Story {
    /// The story in `named`, which can be files, folders and Yarn Spinner projects.
    pub(super) fn find(from: Option<Family>, named: &[PathBuf]) -> Result<Self, CliError> {
        let mut files = Vec::with_capacity(named.len());
        for path in named {
            if path.is_dir() {
                files.append(&mut in_folder(path, from)?);
            } else if yarn_project::is_project(path) {
                files.append(&mut start_first(yarn_project::files(path)?, Family::Yarn));
            } else {
                files.push(path.clone());
            }
        }
        Ok(Self {
            family: Family::resolve(from, &files)?,
            named: named.to_vec(),
            files,
        })
    }

    /// `files`, which someone chose one by one.
    pub(super) fn of(family: Family, files: &[PathBuf]) -> Self {
        Self {
            family,
            named: files.to_vec(),
            files: files.to_vec(),
        }
    }
}

/// The files in `folder` that are for `from`, or for the one tool it has a story from.
fn in_folder(folder: &Path, from: Option<Family>) -> Result<Vec<PathBuf>, CliError> {
    if from.is_none_or(|from| from == Family::Yarn)
        && let Some(project) = yarn_project_in(folder)?
    {
        return Ok(start_first(yarn_project::files(&project)?, Family::Yarn));
    }
    let mut groups = discover(folder)?.stories;
    match from {
        Some(from) => groups.retain(|group| group.family == from),
        // A game's folder can have data in JSON or CSV beside its story.
        None if groups.iter().any(|group| !group.family.has_records()) => {
            groups.retain(|group| !group.family.has_records());
        }
        None => {}
    }
    let mut groups = groups.into_iter();
    let Some(Group { family, files, .. }) = groups.next() else {
        return Err(ImportInputError::NoStory {
            path: folder.to_owned(),
        }
        .into());
    };
    if let Some(other) = groups.next() {
        return Err(ImportInputError::StoriesMixed {
            path: folder.to_owned(),
            first: family,
            second: other.family,
        }
        .into());
    }
    Ok(start_first(files, family))
}

/// The Yarn Spinner project in `folder`, if it has only one.
fn yarn_project_in(folder: &Path) -> Result<Option<PathBuf>, CliError> {
    let read_error = |source| CliError::ReadDir {
        path: folder.to_owned(),
        source,
    };
    let mut project = None;
    for entry in fs::read_dir(folder).map_err(read_error)? {
        let path = entry.map_err(read_error)?.path();
        if yarn_project::is_project(&path) && project.replace(path).is_some() {
            return Ok(None);
        }
    }
    Ok(project)
}

fn start_first(mut files: Vec<PathBuf>, family: Family) -> Vec<PathBuf> {
    if files.len() > 1 {
        let start = likely_start(&files, family);
        files[..=start].rotate_right(1);
    }
    files
}

/// The file that defines a block called `Start`, the name Yarn Spinner and Twine give the opening
/// by default, or the first file. Records need their mapping to be read, so they keep the first.
pub(super) fn likely_start(files: &[PathBuf], family: Family) -> usize {
    if family.has_records() {
        return 0;
    }
    convert(&Story::of(family, files), None, None, None)
        .ok()
        .and_then(|converted| {
            let start = converted.report.files.iter().find(|file| {
                file.block_names()
                    .any(|name| name.eq_ignore_ascii_case("start"))
            })?;
            files.iter().position(|path| path.ends_with(&start.file))
        })
        .unwrap_or_default()
}
