//! `import` in the structured protocol: the import report, and the project when one was written.
use crate::error::CliError;
use crate::fs::load_schema;
use crate::migration::{ImportArgs, Outcome};
use crate::schema_inspection::machine_path;
use crate::structured::data::{
    ContentDiagnosticData, StructuredOutcome, SuccessData, diagnostic_records,
};

pub(super) fn run(args: &ImportArgs) -> Result<StructuredOutcome, CliError> {
    let schema = match args.schema.as_deref().map(load_schema).transpose()? {
        Some(loaded) if !loaded.diagnostics.is_empty() => {
            return Ok(StructuredOutcome::content_diagnostics(
                ContentDiagnosticData::ImportSchema {
                    diagnostics: diagnostic_records(&loaded.diagnostics)?,
                },
            ));
        }
        loaded => loaded.and_then(|loaded| loaded.schema),
    };
    let imported = crate::migration::import(args, schema.as_ref())?;
    let project = match &imported.outcome {
        Outcome::Written(root) => Some(machine_path(root)),
        Outcome::Invalid | Outcome::Previewed | Outcome::AwaitingAcceptance => None,
    };
    let report = Box::new(imported.report);
    Ok(if imported.outcome.succeeded() {
        StructuredOutcome::success(SuccessData::Import { report, project })
    } else {
        StructuredOutcome::content_diagnostics(ContentDiagnosticData::Import { report })
    })
}
