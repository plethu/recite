//! The CLI-owned JSON projection of a canonical schema summary.
//!
//! This module is deliberately a presentation boundary.  Input loading stays
//! with the authoritative `SchemaSource` and generated-manifest loaders; the
//! DTOs below never parse schema documents or execute a producer.

use std::io::Write;

use crate::args::InspectSchemaArgs;
use crate::diagnostics::report_diagnostics;
use crate::error::CliError;
use crate::fs::display_path;
use crate::i18n::Messages;

pub(crate) mod error;

mod capabilities;
mod convert;
mod definitions;
mod fingerprints;
mod freshness;
mod input;
mod model;
mod path;
mod provenance;
mod summary;

pub(crate) use path::MachinePathProjection;
pub(crate) use path::machine_path;

use self::error::SchemaInspectionError;
use input::InputFormat;
use model::SchemaInspectionProjection;

/// Version of the CLI inspection projection, independent of schema and
/// generated-manifest versions.
pub(crate) const INSPECTION_FORMAT_VERSION: u32 = 1;

/// Load and project one explicitly supported schema input.
pub(crate) fn run(
    args: InspectSchemaArgs,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
    messages: &Messages,
) -> Result<(), CliError> {
    let format = InputFormat::from_path(&args.schema).ok_or_else(|| {
        CliError::SchemaInspection(SchemaInspectionError::UnsupportedFormat {
            path: args.schema.clone(),
            format: args
                .schema
                .extension()
                .and_then(|extension| extension.to_str())
                .unwrap_or("<none>")
                .to_owned(),
        })
    })?;
    let source = recite_core::read_text(&args.schema).map_err(|source| CliError::Read {
        path: args.schema.clone(),
        source,
    })?;
    let file = display_path(&args.schema);
    let machine_path = machine_path(&args.schema);
    let projected = match format {
        InputFormat::StandaloneToml => recite_core::schema::SchemaSource::load_str(file, &source)
            .into_result()
            .map(|(source, warnings)| {
                let projection = SchemaInspectionProjection::from_source(&source, machine_path);
                (projection, warnings)
            }),
        InputFormat::GeneratedJson => recite_core::schema::load_schema_manifest_str(file, &source)
            .into_result()
            .map(|(schema, warnings)| {
                let projection = SchemaInspectionProjection::from_generated(&schema, machine_path);
                (projection, warnings)
            }),
    };
    let (projection, warnings) = match projected {
        Ok(projected) => projected,
        Err(problems) => {
            report_diagnostics(stderr, messages, problems.iter())?;
            return Err(CliError::SchemaInspection(
                SchemaInspectionError::Malformed {
                    path: args.schema,
                    format: format.name(),
                },
            ));
        }
    };
    let loaded = projection?;
    report_diagnostics(stderr, messages, warnings.iter())?;

    serde_json::to_writer_pretty(&mut *stdout, &loaded)
        .map_err(SchemaInspectionError::Json)
        .map_err(CliError::SchemaInspection)?;
    writeln!(stdout)?;
    Ok(())
}
