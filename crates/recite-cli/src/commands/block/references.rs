//! The project files besides dialogue that name a block: the manifest's scenes and the runtime
//! fixtures' choices.

use std::path::{Path, PathBuf};

use recite_config::ProjectDiscoveryReport;
use toml_edit::{DocumentMut, Item};

use crate::error::CliError;

/// A project file rewritten to name the renamed block.
pub(super) struct Rewrite {
    pub(super) path: PathBuf,
    pub(super) text: String,
}

/// The manifest and fixtures of `report` with every mention of block `from` renamed to `to`.
///
/// A scene's `block` and a fixture's `[choices]` key name a block by its bare name. Coverage
/// requirement files passed with `--require` aren't part of the project, so they aren't found.
pub(super) fn rename(
    report: &ProjectDiscoveryReport,
    from: &str,
    to: &str,
) -> Result<Vec<Rewrite>, CliError> {
    let manifest = report.manifest();
    let mut rewrites = Vec::new();
    if let Some(text) = rewrite(manifest.manifest_path(), |document| {
        rename_scene_blocks(document, from, to)
    })? {
        rewrites.push(Rewrite {
            path: manifest.manifest_path().to_owned(),
            text,
        });
    }
    let (fixtures, _) = manifest.discover_fixtures();
    for fixture in fixtures {
        if let Some(text) = rewrite(fixture.path(), |document| {
            rename_choice_key(document, from, to)
        })? {
            rewrites.push(Rewrite {
                path: fixture.path().to_owned(),
                text,
            });
        }
    }
    Ok(rewrites)
}

/// The file at `path` after `edit`, or `None` when `edit` finds nothing to change.
fn rewrite(
    path: &Path,
    edit: impl FnOnce(&mut DocumentMut) -> bool,
) -> Result<Option<String>, CliError> {
    let text = std::fs::read_to_string(path).map_err(|source| CliError::Read {
        path: path.to_owned(),
        source,
    })?;
    // A file that doesn't parse is reported by validation, not rewritten here.
    let Ok(mut document) = text.parse::<DocumentMut>() else {
        return Ok(None);
    };
    Ok(edit(&mut document).then(|| document.to_string()))
}

/// Renames `block = "from"` in every `[[scenes]]` table, keeping its formatting; whether any did.
fn rename_scene_blocks(document: &mut DocumentMut, from: &str, to: &str) -> bool {
    let Some(scenes) = document
        .get_mut("scenes")
        .and_then(Item::as_array_of_tables_mut)
    else {
        return false;
    };
    let mut renamed = false;
    for scene in scenes.iter_mut() {
        if let Some(value) = scene.get_mut("block").and_then(Item::as_value_mut)
            && value.as_str() == Some(from)
        {
            let decor = value.decor().clone();
            *value = to.into();
            *value.decor_mut() = decor;
            renamed = true;
        }
    }
    renamed
}

/// Renames the `from` key of the `[choices]` table, keeping its value; whether it was there.
fn rename_choice_key(document: &mut DocumentMut, from: &str, to: &str) -> bool {
    let Some(choices) = document
        .get_mut("choices")
        .and_then(Item::as_table_like_mut)
    else {
        return false;
    };
    let Some(value) = choices.remove(from) else {
        return false;
    };
    let _ = choices.insert(to, value);
    true
}
