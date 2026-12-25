//! Validates every generated file together, as the project they become, and settles the status.
use recite_compiler::compile::{CompileError, CompileInput, CompileOptions};
use recite_core::compiled::{SchemaFingerprint, validate_compiled_dialogue};
use recite_core::schema::ProjectSchema;

use crate::builder::Generated;
use crate::{Action, ImportError, ImportItem, ImportReport, ImportStatus, SourceFamily, speakers};

pub(super) fn report(
    family: SourceFamily,
    schema: Option<&ProjectSchema>,
    generated: Vec<Generated>,
) -> Result<ImportReport, ImportError> {
    let mut report = ImportReport::empty(family);
    report.files.reserve(generated.len());
    for file in generated {
        report.default_block = report.default_block.or(file.default_block);
        for speaker in file.speakers {
            if !report.speakers.contains(&speaker) {
                report.speakers.push(speaker);
            }
        }
        report.items.extend(file.items);
        report.files.push(file.source);
    }
    let options = CompileOptions::for_asset(
        "migration",
        schema.map_or(
            SchemaFingerprint::NoSchema,
            ProjectSchema::canonical_fingerprint,
        ),
    )?;
    let inputs = report
        .files
        .iter()
        .map(|file| CompileInput::new(&file.path, &file.source))
        .collect();
    let (compiled, unresolved) = speakers::compile(inputs, options, schema, &report.files)?;
    report.items.extend(unresolved);
    let valid_output = match compiled.dialogue {
        Some(dialogue) => {
            validate_compiled_dialogue(&dialogue)
                .map_err(|error| CompileError::Serialization(error.to_string()))?;
            true
        }
        None => false,
    };
    report.native_diagnostics = compiled
        .diagnostics
        .iter()
        .map(|diagnostic| diagnostic.record())
        .collect::<Result<_, _>>()?;
    report.status = status(valid_output, &report.items);
    Ok(report)
}

/// The report for files that say nothing.
pub(super) fn nothing(
    family: SourceFamily,
    items: Vec<ImportItem>,
) -> Result<ImportReport, ImportError> {
    let mut report = ImportReport::empty(family);
    report.status = status(true, &items);
    report.items = items;
    Ok(report)
}

/// `is_valid` is whether the generated sources compile.
pub(super) fn status(is_valid: bool, items: &[ImportItem]) -> ImportStatus {
    if !is_valid || items.iter().any(|item| item.action == Action::Rejected) {
        ImportStatus::Invalid
    } else if items.is_empty() {
        ImportStatus::Complete
    } else {
        ImportStatus::Partial
    }
}
