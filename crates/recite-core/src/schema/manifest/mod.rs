mod decode;
pub(crate) mod lower;
mod producer;
pub(crate) mod raw;
mod raw_json;
mod raw_named;
pub(crate) mod raw_toml;
mod raw_value;
mod spans;
pub(crate) mod validate;

pub(crate) use decode::decode_toml;
pub(crate) use spans::TomlSpanIndex;

use crate::Diagnostic;
use crate::diagnostic_contracts::arguments;
use crate::diagnostic_contracts::schema::source as source_contracts;
use serde_json::Value;

use super::ProjectSchema;
use decode::decode_json;
use lower::{ManifestLoadOptions, lower_manifest};
use spans::json_error_span;

/// Result of loading a generated schema manifest.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SchemaLoadReport {
    /// Present unless `diagnostics` has an error.
    pub schema: Option<ProjectSchema>,
    pub diagnostics: Vec<Diagnostic>,
}

impl SchemaLoadReport {
    /// The schema and any warnings about it, or what stopped it loading.
    ///
    /// # Errors
    /// Every diagnostic, when at least one is an error.
    pub fn into_result(self) -> Result<(ProjectSchema, Vec<Diagnostic>), Vec<Diagnostic>> {
        match self.schema {
            Some(schema) => Ok((schema, self.diagnostics)),
            None => Err(self.diagnostics),
        }
    }
}

/// Load a generated JSON schema manifest into the canonical schema model.
#[must_use]
pub fn load_schema_manifest_str(file: impl Into<String>, source: &str) -> SchemaLoadReport {
    load_schema_manifest_str_with_options(file, source, ManifestLoadOptions::default())
}

/// Load a manifest for producer freshness comparison.
///
/// Freshness comparison needs to report duplicate producer fingerprints as a
/// typed comparison result. This mode retains those entries in the lowered
/// model, while ordinary schema loading remains strict and diagnostic.
#[must_use]
pub fn load_schema_manifest_for_freshness_str(
    file: impl Into<String>,
    source: &str,
) -> SchemaLoadReport {
    load_schema_manifest_str_with_options(
        file,
        source,
        ManifestLoadOptions {
            allow_duplicate_producer_fingerprints: true,
        },
    )
}

fn load_schema_manifest_str_with_options(
    file: impl Into<String>,
    source: &str,
    options: ManifestLoadOptions,
) -> SchemaLoadReport {
    let file = file.into();
    let mut raw = match decode_json(source) {
        Ok(raw) => raw,
        Err(error) => {
            return SchemaLoadReport {
                schema: None,
                diagnostics: vec![source_contracts::JSON_PARSE.error(
                    format!("malformed schema manifest: {error}"),
                    json_error_span(&file, &error),
                    arguments::Detail {
                        detail: error.to_string(),
                    },
                )],
            };
        }
    };
    if let Ok(json) = serde_json::from_str::<Value>(source) {
        raw_json::preserve_json_number_lexemes(&mut raw, &json);
    }

    lower_manifest(&file, source, raw, options)
}
