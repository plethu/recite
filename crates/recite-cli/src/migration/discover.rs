//! Finds what the guided import can offer under a folder: stories grouped by the tool they were
//! written for, schemas, and JSON/CSV field mappings.
use std::fs;
use std::path::{Path, PathBuf};

use recite_import::{FieldMapping, record_fields};

use super::Family;
use crate::error::CliError;

/// Folders nested deeper than this are left out, so running in a large folder stays quick; a
/// story further down can be named directly.
const MAX_DEPTH: usize = 6;

#[derive(Debug, Default)]
pub(super) struct Found {
    /// Largest group first.
    pub(super) stories: Vec<Group>,
    pub(super) schemas: Vec<PathBuf>,
    pub(super) mappings: Vec<PathBuf>,
}

#[derive(Debug, Eq, PartialEq)]
pub(super) struct Group {
    pub(super) family: Family,
    /// Sorted by path.
    pub(super) files: Vec<PathBuf>,
}

pub(super) enum Kind {
    Story(Family),
    Schema,
    Mapping,
}

pub(super) fn discover(folder: &Path) -> Result<Found, CliError> {
    let mut found = Found::default();
    walk(folder, folder, 0, &mut |path, kind| match kind {
        Kind::Story(family) => {
            match found
                .stories
                .iter_mut()
                .find(|group| group.family == family)
            {
                Some(group) => group.files.push(path),
                None => found.stories.push(Group {
                    family,
                    files: vec![path],
                }),
            }
        }
        Kind::Schema => found.schemas.push(path),
        Kind::Mapping => found.mappings.push(path),
    })?;
    for group in &mut found.stories {
        group.files.sort();
    }
    found.stories.sort_by(|left, right| {
        right
            .files
            .len()
            .cmp(&left.files.len())
            .then(left.family.cmp(&right.family))
    });
    found.schemas.sort();
    found.mappings.sort();
    Ok(found)
}

/// What a file holds, reading JSON and CSV to tell records from schemas and mappings.
pub(super) fn classify(path: &Path) -> Option<Kind> {
    let family = Family::of_path(path)?;
    if !family.has_records() {
        return Some(Kind::Story(family));
    }
    let name = path.file_name()?.to_str()?;
    if family == Family::Json && (name == "schema.json" || name.ends_with(".schema.json")) {
        return Some(Kind::Schema);
    }
    let source = recite_core::read_text(path).ok()?;
    if record_fields(family.into(), &source).is_some() {
        Some(Kind::Story(family))
    } else if family == Family::Json && serde_json::from_str::<FieldMapping>(&source).is_ok() {
        Some(Kind::Mapping)
    } else {
        None
    }
}

/// Visits files as project discovery does: excluded names are skipped and symlinked folders are
/// never followed. Paths keep `folder` as their prefix, without a leading `./`.
fn walk(
    folder: &Path,
    directory: &Path,
    depth: usize,
    visit: &mut dyn FnMut(PathBuf, Kind),
) -> Result<(), CliError> {
    let read_error = |source| CliError::ReadDir {
        path: directory.to_owned(),
        source,
    };
    for entry in fs::read_dir(directory).map_err(read_error)? {
        let entry = entry.map_err(read_error)?;
        if entry
            .file_name()
            .to_str()
            .is_none_or(recite_config::is_excluded_source_name)
        {
            continue;
        }
        let path = entry.path();
        let file_type = entry.file_type().map_err(read_error)?;
        if file_type.is_dir() {
            if depth < MAX_DEPTH {
                walk(folder, &path, depth + 1, visit)?;
            }
        } else if path.is_file()
            && let Some(kind) = classify(&path)
        {
            let shown = if folder == Path::new(".") {
                path.trim_prefix(folder).to_owned()
            } else {
                path
            };
            visit(shown, kind);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;
