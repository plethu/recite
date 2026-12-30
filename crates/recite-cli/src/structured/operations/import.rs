//! `import` in the structured protocol: the import report, and the project when one was written.
use crate::error::CliError;
use crate::migration::{
    ImportArgs, Outcome,
    schema::{self, CapturedSchema},
};
use crate::schema_inspection::machine_path;
use crate::structured::data::{StructuredOutcome, diagnostic_records};
use recite_protocol::conversion::{Conversion, InvalidProject};

pub(super) fn run(args: &ImportArgs) -> Result<StructuredOutcome, CliError> {
    let schema = match args.schema.as_deref().map(schema::capture).transpose()? {
        Some((bytes, loaded)) => match loaded.into_result() {
            Ok((model, _warnings)) => Some(CapturedSchema::new(model, bytes)),
            Err(problems) => {
                return Ok(StructuredOutcome::Conversion(Conversion::Invalid(
                    InvalidProject {
                        diagnostics: diagnostic_records(&problems)?,
                    },
                )));
            }
        },
        None => None,
    };
    let imported = crate::migration::import(args, schema.as_ref())?;
    let project = match &imported.outcome {
        Outcome::Written(written) => Some(machine_path(&written.root)),
        Outcome::Invalid | Outcome::Previewed(_) | Outcome::AwaitingAcceptance(_) => None,
    };
    let readiness = imported.outcome.readiness();
    let report = Box::new(imported.report);
    Ok(StructuredOutcome::Conversion(
        if imported.outcome.succeeded() {
            Conversion::Import {
                report,
                project,
                readiness,
            }
        } else {
            Conversion::RefusedImport { report, readiness }
        },
    ))
}
