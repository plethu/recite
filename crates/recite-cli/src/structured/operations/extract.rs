//! `extract` in the structured protocol: the catalogue's entries, or the file they were written to.
use std::path::Path;

use recite_compiler::pot::PotExtractionReport;

use super::{SchemaLoad, naming_output, schema_or_diagnostics};
use crate::args::ExtractArgs;
use crate::error::CliError;
use crate::fs::{LooseKeys, SourceSet, reject_output_input_alias, write_staged};
use crate::structured::data::{
    CatalogEntry, ContentDiagnosticData, StructuredOutcome, SuccessData, artifact_metadata,
    diagnostic_records,
};

pub(super) fn run(args: &ExtractArgs) -> Result<StructuredOutcome, CliError> {
    let sources = SourceSet::read(&args.paths, LooseKeys::AsTyped)?;
    if let Some(output) = &args.output {
        reject_output_input_alias(output, &sources.named_paths())?;
    }
    let inputs = sources.named_inputs();
    let choice = sources.effective_schema(args.schema.as_deref())?;
    let (schema, mut records) = match schema_or_diagnostics(choice.path.as_deref())? {
        SchemaLoad::Loaded { schema, warnings } => (schema, warnings),
        SchemaLoad::Diagnostics(diagnostics) => {
            return Ok(StructuredOutcome::content_diagnostics(
                ContentDiagnosticData::Extract { diagnostics },
            ));
        }
    };
    let mut report = match schema.as_deref() {
        Some(schema) => recite_compiler::pot::extract_pot_with_schema(inputs, schema),
        None => recite_compiler::pot::extract_pot(inputs),
    };
    sources.relocate(&mut report.diagnostics);
    records.extend(diagnostic_records(&report.diagnostics)?);
    outcome(report, records, args.output.as_deref())
}

fn outcome(
    report: PotExtractionReport,
    diagnostics: Vec<recite_core::DiagnosticRecord>,
    output: Option<&Path>,
) -> Result<StructuredOutcome, CliError> {
    let Some(catalog) = report.catalog else {
        return Ok(StructuredOutcome::content_diagnostics(
            ContentDiagnosticData::Extract { diagnostics },
        ));
    };

    if let Some(output) = output {
        naming_output(output, write_staged(output, &catalog.to_pot_string()))?;
        let artifact = artifact_metadata(output)?;
        return Ok(StructuredOutcome::success(SuccessData::ExtractArtifact {
            diagnostics,
            artifact,
        }));
    }

    let entries = catalog
        .entries
        .iter()
        .map(CatalogEntry::from)
        .collect::<Vec<_>>();
    Ok(StructuredOutcome::success(SuccessData::ExtractEntries {
        diagnostics,
        entries,
    }))
}
