use recite_core::{DiagnosticRecord, SourceSpan};
use serde::{Deserialize, Serialize};

/// Explicit input family; migration never guesses a format from content.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum SourceFamily {
    Json,
    Csv,
    Twee,
    Ink,
    Yarn,
}

/// Location in the original document, not in generated Recite source.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[non_exhaustive]
pub enum Location {
    Document,
    Text {
        span: SourceSpan,
    },
    Json {
        pointer: String,
    },
    Csv {
        row: u64,
        column: usize,
        header: String,
    },
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[non_exhaustive]
pub struct Provenance {
    pub file: String,
    pub location: Location,
    pub record_key: String,
}

/// Explicit flat-record field mapping. JSON input is an array of objects;
/// CSV input has a header row. Field names are case-sensitive.
#[derive(Clone, Debug, Eq, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
#[non_exhaustive]
pub struct FieldMapping {
    pub block: String,
    pub text: String,
    pub id: Option<String>,
    pub speaker: Option<String>,
    pub target: Option<String>,
}

impl FieldMapping {
    #[must_use]
    pub fn new(block: impl Into<String>, text: impl Into<String>) -> Self {
        Self {
            block: block.into(),
            text: text.into(),
            id: None,
            speaker: None,
            target: None,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum Action {
    Rejected,
    Skipped,
    ConvertedWithLoss,
    /// Kept as written for the author to resolve, such as a speaker the schema does not declare.
    Unresolved,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[non_exhaustive]
pub struct ImportItem {
    pub diagnostic: DiagnosticRecord,
    pub provenance: Provenance,
    pub construct: String,
    pub action: Action,
    pub follow_up: String,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[non_exhaustive]
pub struct SourceMapping {
    pub provenance: Provenance,
    pub construct: String,
    pub original_id: Option<String>,
    pub generated_id: String,
    pub generated_line: usize,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum ImportStatus {
    Complete,
    Partial,
    Invalid,
}

/// The result of importing files together. Sources remain inspectable on failure; only
/// Complete/Partial results passed native validation as one project, except that a Partial result
/// may keep speakers the schema does not declare as `Unresolved` items.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[non_exhaustive]
pub struct ImportReport {
    pub format_version: u32,
    pub family: SourceFamily,
    pub status: ImportStatus,
    pub files: Vec<ImportedSource>,
    /// The block the dialogue starts at: the first block of the first file.
    pub default_block: Option<String>,
    /// Every speaker the sources name, in order of first appearance.
    pub speakers: Vec<String>,
    pub items: Vec<ImportItem>,
    pub native_diagnostics: Vec<DiagnosticRecord>,
}

/// The Recite source generated from one input file.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[non_exhaustive]
pub struct ImportedSource {
    /// The input's source identity, as in its items' provenance.
    pub file: String,
    /// The project-relative path the source is written to.
    pub path: String,
    pub source: String,
    /// Generated lines are numbered within `source`.
    pub mappings: Vec<SourceMapping>,
}

impl ImportedSource {
    /// How many generated records came from one source construct, such as `line`.
    #[must_use]
    pub fn count(&self, construct: &str) -> usize {
        self.mappings
            .iter()
            .filter(|mapping| mapping.construct == construct)
            .count()
    }

    /// The names the source tool gave the blocks this file defines.
    pub fn block_names(&self) -> impl Iterator<Item = &str> {
        self.mappings
            .iter()
            .filter(|mapping| mapping.construct == "block")
            .filter_map(|mapping| mapping.original_id.as_deref())
    }
}
