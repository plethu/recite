//! Keep the supplied schema's model and its original bytes together.
use std::{fs, io, path::Path};

use recite_core::schema::{ProjectSchema, SchemaLoadReport, load_schema_manifest_str};

use crate::error::CliError;
use crate::fs::display_path;

pub(crate) struct CapturedSchema {
    pub(super) model: ProjectSchema,
    pub(super) bytes: Vec<u8>,
}

impl CapturedSchema {
    pub(crate) const fn new(model: ProjectSchema, bytes: Vec<u8>) -> Self {
        Self { model, bytes }
    }
}

pub(crate) fn capture(path: &Path) -> Result<(Vec<u8>, SchemaLoadReport), CliError> {
    let read = |source| CliError::Read {
        path: path.to_owned(),
        source,
    };
    let bytes = fs::read(path).map_err(read)?;
    let source = std::str::from_utf8(&bytes)
        .map_err(|error| read(io::Error::new(io::ErrorKind::InvalidData, error)))?;
    let report = load_schema_manifest_str(
        display_path(path),
        source.strip_prefix('\u{feff}').unwrap_or(source),
    );
    Ok((bytes, report))
}
