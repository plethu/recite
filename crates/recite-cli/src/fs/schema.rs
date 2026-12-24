use std::io::Write;
use std::path::Path;

use recite_core::schema::{
    ProjectSchema, SchemaLoadReport, load_schema_manifest_for_freshness_str,
    load_schema_manifest_str,
};

use super::paths::display_path;
use crate::diagnostics::report_diagnostics;
use crate::error::CliError;
use crate::i18n::Messages;

/// The schema at `schema_path`, when there is one. Warnings about it are reported here.
pub(crate) fn load_optional_schema(
    schema_path: Option<&Path>,
    stderr: &mut dyn Write,
    messages: &Messages,
) -> Result<Option<ProjectSchema>, CliError> {
    let Some(schema_path) = schema_path else {
        return Ok(None);
    };

    let report = load_schema(schema_path)?;
    report_diagnostics(stderr, messages, report.diagnostics.iter())?;
    match report.into_result() {
        Ok((schema, _reported)) => Ok(Some(schema)),
        Err(_reported) => Err(CliError::Diagnostics),
    }
}

/// Says when an explicit `--schema` is not the schema the project declares; the explicit one wins.
pub(crate) fn warn_schema_choice(
    stderr: &mut dyn Write,
    messages: &Messages,
    choice: &super::SchemaChoice,
) -> Result<(), CliError> {
    if let (Some(given), Some(declared)) = (&choice.path, &choice.differs_from) {
        writeln!(
            stderr,
            "{}",
            messages.format(
                crate::i18n::MsgId::CliWarningSchemaDiffers,
                [
                    ("given", display_path(given)),
                    ("declared", display_path(declared))
                ],
            )
        )?;
    }
    Ok(())
}

pub(crate) fn load_schema(schema_path: &Path) -> Result<SchemaLoadReport, CliError> {
    let source = recite_core::read_text(schema_path).map_err(|source| CliError::Read {
        path: schema_path.to_owned(),
        source,
    })?;
    Ok(load_schema_manifest_str(display_path(schema_path), &source))
}

pub(crate) fn load_schema_for_freshness(schema_path: &Path) -> Result<SchemaLoadReport, CliError> {
    let source = recite_core::read_text(schema_path).map_err(|source| CliError::Read {
        path: schema_path.to_owned(),
        source,
    })?;
    Ok(load_schema_manifest_for_freshness_str(
        display_path(schema_path),
        &source,
    ))
}
