use std::path::Path;

use recite_core::diagnostic_contracts::{arguments, schema::source as source_contracts};
use recite_core::{Diagnostic, SourcePosition, SourceSpan};

use super::SchemaKind;

pub(super) fn schema_kind(path: &Path) -> SchemaKind {
    match path
        .extension()
        .and_then(|extension| extension.to_str())
        .map(str::to_ascii_lowercase)
        .as_deref()
    {
        Some("toml") => SchemaKind::Toml,
        Some("json") => SchemaKind::Json,
        _ => SchemaKind::Unknown,
    }
}

pub(super) fn schema_io_diagnostic(file: String, error: &std::io::Error) -> Vec<Diagnostic> {
    schema_read_diagnostic(
        file,
        format!("failed to read schema manifest: {error}"),
        error.to_string(),
    )
}

pub(super) fn schema_unavailable_diagnostic(file: String) -> Vec<Diagnostic> {
    schema_read_diagnostic(
        file,
        "schema format is unavailable for this file extension".to_owned(),
        "expected .toml or .json".to_owned(),
    )
}

fn schema_read_diagnostic(file: String, message: String, detail: String) -> Vec<Diagnostic> {
    let Ok(start) = SourcePosition::new(1, 1) else {
        return Vec::new();
    };
    vec![source_contracts::READ.error(
        message,
        SourceSpan::new(file, start, None),
        arguments::Detail { detail },
    )]
}
