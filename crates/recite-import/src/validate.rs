//! Validates every generated file together, as the project they become, and settles the status.
use recite_compiler::compile::{CompileError, CompileInput, CompileOptions};
use recite_core::compiled::{SchemaFingerprint, validate_compiled_dialogue};
use recite_core::schema::ProjectSchema;

use crate::builder::Generated;
use crate::{Action, ImportError, ImportReport, ImportRequest, ImportStatus, speakers};

/// The shape of [`ImportReport`]; it changes when a field changes meaning or goes away.
const REPORT_FORMAT_VERSION: u32 = 2;

pub(super) fn report(
    request: &ImportRequest<'_>,
    generated: Vec<Generated>,
) -> Result<ImportReport, ImportError> {
    let mut report = ImportReport {
        format_version: REPORT_FORMAT_VERSION,
        family: request.family,
        status: ImportStatus::Invalid,
        files: Vec::with_capacity(generated.len()),
        default_block: None,
        speakers: Vec::new(),
        items: Vec::new(),
        native_diagnostics: Vec::new(),
    };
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
        request.schema.map_or(
            SchemaFingerprint::NoSchema,
            ProjectSchema::canonical_fingerprint,
        ),
    )?;
    let inputs = report
        .files
        .iter()
        .map(|file| CompileInput::new(&file.path, &file.source))
        .collect();
    let (compiled, unresolved) = speakers::compile(inputs, options, request.schema, &report.files)?;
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
    report.status = if !valid_output
        || report
            .items
            .iter()
            .any(|item| item.action == Action::Rejected)
    {
        ImportStatus::Invalid
    } else if report.items.is_empty() {
        ImportStatus::Complete
    } else {
        ImportStatus::Partial
    };
    Ok(report)
}
