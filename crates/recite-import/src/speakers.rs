//! A speaker the schema does not declare is kept as written and reported once for review, so one
//! unmapped character name does not reject an otherwise valid import.
use std::collections::BTreeSet;

use recite_compiler::compile::{CompileInput, CompileOptions, CompileRequest, ModelCompileReport};
use recite_core::diagnostic_contracts::compiler::project as project_contracts;
use recite_core::{Diagnostic, DiagnosticArgumentValue, DiagnosticSeverity, schema::ProjectSchema};

use crate::{Action, ImportError, ImportItem, ImportedSource, Location, Provenance};

/// Compile the generated source. When speakers missing from the schema are its only errors,
/// compile again without the speaker registry, so everything else is still validated, and return
/// each missing speaker once as a review item at its first use in the input.
pub(super) fn compile(
    inputs: Vec<CompileInput>,
    options: CompileOptions,
    schema: Option<&ProjectSchema>,
    sources: &[ImportedSource],
) -> Result<(ModelCompileReport, Vec<ImportItem>), ImportError> {
    let report = CompileRequest::new(inputs.clone(), options.clone(), schema).model()?;
    let Some(schema) = schema else {
        return Ok((report, Vec::new()));
    };
    let mut errors = report
        .diagnostics
        .iter()
        .filter(|diagnostic| diagnostic.severity == DiagnosticSeverity::Error)
        .peekable();
    if errors.peek().is_none()
        || !errors.all(|diagnostic| &diagnostic.code == project_contracts::UNKNOWN_SPEAKER.code())
    {
        return Ok((report, Vec::new()));
    }
    let mut reported = BTreeSet::new();
    let items = report
        .diagnostics
        .iter()
        .filter(|diagnostic| &diagnostic.code == project_contracts::UNKNOWN_SPEAKER.code())
        .filter(|diagnostic| reported.insert(speaker(diagnostic)))
        .map(|diagnostic| item(diagnostic, sources))
        .collect::<Result<Vec<_>, _>>()?;
    let mut open = schema.clone();
    open.speakers.clear();
    let report = CompileRequest::new(inputs, options, Some(&open)).model()?;
    Ok((report, items))
}

fn speaker(diagnostic: &Diagnostic) -> String {
    match diagnostic
        .presentation
        .as_ref()
        .and_then(|presentation| presentation.arguments().get("speaker"))
    {
        Some(DiagnosticArgumentValue::String(speaker)) => speaker.clone(),
        _ => diagnostic.message.clone(),
    }
}

fn item(diagnostic: &Diagnostic, sources: &[ImportedSource]) -> Result<ImportItem, ImportError> {
    let line = usize::try_from(diagnostic.span.start.line()).unwrap_or(usize::MAX);
    let source = sources
        .iter()
        .find(|source| source.path == diagnostic.span.file);
    let provenance = source
        .and_then(|source| {
            source
                .mappings
                .iter()
                .find(|mapping| mapping.generated_line == line)
        })
        .map_or_else(
            || Provenance {
                file: source.map_or_else(String::new, |source| source.file.clone()),
                location: Location::Document,
                record_key: "document".to_owned(),
            },
            |mapping| mapping.provenance.clone(),
        );
    Ok(ImportItem {
        diagnostic: diagnostic.record()?,
        provenance,
        construct: "speaker".to_owned(),
        action: Action::Unresolved,
        migration_finding: None,
        follow_up: "Declare this speaker in the schema, or correct the name in the input, then \
                    import again."
            .to_owned(),
    })
}
