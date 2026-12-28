//! Finds what the guided import can offer under a folder: stories grouped by the tool they were
//! written for, schemas, and JSON/CSV field mappings.
use std::fs;
use std::path::{Path, PathBuf};

use recite_import::{FieldMapping, is_exported_project, record_fields};

use super::{Family, yarn_project};
use crate::error::CliError;

/// How deep the guided import looks, so running it in a large folder stays quick; a story further
/// down can be named directly.
pub(super) const MAX_DEPTH: usize = 6;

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
    /// Whether it's one file that says what a whole project has.
    pub(super) is_project: bool,
}

impl Group {
    pub(super) fn project(family: Family, path: PathBuf) -> Self {
        Self {
            family,
            files: vec![path],
            is_project: true,
        }
    }

    /// What it was written with.
    pub(super) fn tool(&self) -> &'static str {
        if self.is_project && self.family == Family::Json {
            "Recite"
        } else {
            self.family.tool()
        }
    }
}

pub(super) enum Kind {
    Story(Family),
    /// A Yarn Spinner project, or one that Recite exported as JSON.
    Project(Family),
    Schema,
    Mapping,
}

/// Looks in folders up to `max_depth` below `folder`.
pub(super) fn discover(folder: &Path, max_depth: usize) -> Result<Found, CliError> {
    let mut found = Found::default();
    walk(folder, folder, max_depth, &mut |path, kind| match kind {
        Kind::Story(family) => {
            match found
                .stories
                .iter_mut()
                .find(|group| group.family == family && !group.is_project)
            {
                Some(group) => group.files.push(path),
                None => found.stories.push(Group {
                    family,
                    files: vec![path],
                    is_project: false,
                }),
            }
        }
        Kind::Project(family) => found.stories.push(Group::project(family, path)),
        Kind::Schema => found.schemas.push(path),
        Kind::Mapping => found.mappings.push(path),
    })?;
    let is_yarn_project = |group: &Group| group.is_project && group.family == Family::Yarn;
    if found.stories.iter().any(is_yarn_project) {
        // The project says which of the scripts are its own.
        found
            .stories
            .retain(|group| group.is_project || group.family != Family::Yarn);
    }
    for group in &mut found.stories {
        group.files.sort();
    }
    found.stories.sort_by(|left, right| {
        right
            .files
            .len()
            .cmp(&left.files.len())
            .then(left.family.cmp(&right.family))
            .then(left.files.cmp(&right.files))
    });
    found.schemas.sort();
    found.mappings.sort();
    Ok(found)
}

/// What a file holds, reading JSON and CSV to tell records from schemas and mappings.
pub(super) fn classify(path: &Path) -> Option<Kind> {
    if yarn_project::is_project(path) {
        return Some(Kind::Project(Family::Yarn));
    }
    let family = Family::of_path(path)?;
    if !family.has_records() {
        return Some(Kind::Story(family));
    }
    let name = path.file_name()?.to_str()?;
    if family == Family::Json && (name == "schema.json" || name.ends_with(".schema.json")) {
        return Some(Kind::Schema);
    }
    let source = recite_core::read_text(path).ok()?;
    if family == Family::Json && is_exported_project(&source) {
        Some(Kind::Project(Family::Json))
    } else if let Some(fields) = record_fields(family.into(), &source) {
        (!is_yarn_string_table(&fields)).then_some(Kind::Story(family))
    } else if family == Family::Json && serde_json::from_str::<FieldMapping>(&source).is_ok() {
        Some(Kind::Mapping)
    } else {
        None
    }
}

/// Whether records with `fields` are the translations of a Yarn Spinner story.
fn is_yarn_string_table(fields: &[String]) -> bool {
    let has = |name: &str| fields.iter().any(|field| field == name);
    has("lineNumber") && has("lock")
}

/// Visits files as project discovery does: excluded names are skipped and symlinked folders are
/// never followed. Paths keep `folder` as their prefix, without a leading `./`.
fn walk(
    folder: &Path,
    directory: &Path,
    max_depth: usize,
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
            if max_depth > 0 {
                walk(folder, &path, max_depth - 1, visit)?;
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
