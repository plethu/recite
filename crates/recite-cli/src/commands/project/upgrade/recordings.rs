//! Recording sidecars after an upgrade: a migration changes how lines are written, never what is
//! said, so recorded and approved work that was current stays current.

use std::collections::BTreeMap;

use recite_compiler::authoring::{ProjectUpgrade, carry_recording_revisions, recording_items};
use recite_compiler::compile::{CompileInput, CompileRequest};
use recite_core::DocumentKey;
use recite_core::compiled::CompiledDialogue;
use recite_core::po::PoDocument;
use recite_core::schema::ProjectSchema;

use super::KeyedTexts;
use crate::commands::project_files::ProjectFiles;
use crate::commands::recording::StoredSidecar;
use crate::error::{CliError, LocalisationError};
use crate::fs::compile_options;

/// A sidecar the upgrade rewrites: where it is, its text now and its text after.
pub(super) struct SidecarChange {
    pub(super) stored: StoredSidecar,
    pub(super) after: String,
}

/// Every stored sidecar whose current revisions move with the upgraded sources and catalogues.
pub(super) fn changes(
    project: &ProjectFiles,
    before: &KeyedTexts,
    upgrade: &ProjectUpgrade,
) -> Result<Vec<SidecarChange>, CliError> {
    if !project.root.join("recording").is_dir() {
        return Ok(Vec::new());
    }
    let upgraded_schema = upgrade
        .schema_source
        .as_ref()
        .map(|source| source.schema())
        .or(project.schema.as_ref());
    let (Some(old), Some(new)) = (
        compiled(&before.texts.sources, project.schema.as_ref())?,
        compiled(&upgrade.texts.sources, upgraded_schema)?,
    ) else {
        return Ok(Vec::new());
    };
    // The source language, then each language a catalogue names.
    let languages = std::iter::once(None).chain(project.recording_locales().into_iter().map(Some));
    let mut changes = Vec::new();
    for locale in languages {
        let catalog = locale
            .as_deref()
            .and_then(|locale| project.recording_catalog(locale));
        let stored = StoredSidecar::read(&project.root, locale.as_deref())?;
        if stored.source.is_none() {
            continue;
        }
        let old_catalog = catalog.map(|catalog| &catalog.document);
        let new_catalog = match catalog {
            Some(catalog) => upgraded(&catalog.display, upgrade)?,
            None => None,
        };
        let old_items = recording_items(&old, &project.direction, old_catalog);
        let new_items = recording_items(
            &new,
            &project.direction,
            new_catalog.as_ref().or(old_catalog),
        );
        if let Some(carried) = carry_recording_revisions(&stored.sidecar, &old_items, &new_items) {
            changes.push(SidecarChange {
                stored,
                after: carried.to_toml_string(),
            });
        }
    }
    Ok(changes)
}

/// The project's dialogue compiled from `sources`; none when they compile to no asset.
pub(super) fn compiled(
    sources: &BTreeMap<DocumentKey, String>,
    schema: Option<&ProjectSchema>,
) -> Result<Option<CompiledDialogue>, CliError> {
    let options = compile_options("recording.recitec", schema)?;
    let inputs = sources
        .iter()
        .map(|(key, text)| CompileInput::new(key.as_str(), text.as_str()));
    let report = CompileRequest::new(inputs, options, schema).asset()?;
    Ok(report.asset.map(|asset| asset.dialogue))
}

/// The catalogue as the upgrade leaves it, when the upgrade changed it.
fn upgraded(display: &str, upgrade: &ProjectUpgrade) -> Result<Option<PoDocument>, CliError> {
    let Some(text) = DocumentKey::new(display)
        .ok()
        .and_then(|key| upgrade.texts.catalogs.get(&key))
    else {
        return Ok(None);
    };
    PoDocument::parse_with_path(display, text.clone())
        .map(Some)
        .map_err(|error| {
            CliError::Localisation(LocalisationError::CatalogMalformed {
                catalog: display.to_owned(),
                detail: error.to_string(),
            })
        })
}
