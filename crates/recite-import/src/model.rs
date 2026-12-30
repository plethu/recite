use recite_core::{DiagnosticRecord, SourceSpan};
use serde::{Deserialize, Serialize};

use crate::OriginalNames;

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
    Articy,
}

/// Location in the original document, not in generated Recite source.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[non_exhaustive]
#[serde(deny_unknown_fields)]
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

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
#[serde(deny_unknown_fields)]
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

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum Action {
    Rejected,
    Skipped,
    ConvertedWithLoss,
    /// Kept as written for the author to resolve, such as a speaker the schema does not declare.
    Unresolved,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[non_exhaustive]
#[serde(deny_unknown_fields)]
pub struct ImportItem {
    pub diagnostic: DiagnosticRecord,
    pub provenance: Provenance,
    pub construct: String,
    pub action: Action,
    pub follow_up: String,
    #[serde(skip)]
    pub(crate) migration_finding: Option<crate::MigrationFinding>,
}

impl PartialEq for ImportItem {
    fn eq(&self, other: &Self) -> bool {
        // Guidance is available during import. Equality also applies to stored reports.
        self.diagnostic == other.diagnostic
            && self.provenance == other.provenance
            && self.construct == other.construct
            && self.action == other.action
            && self.follow_up == other.follow_up
    }
}

impl Eq for ImportItem {}

impl ImportItem {
    /// Guidance from the importer that identified a passage it left unconverted.
    #[must_use]
    pub const fn migration_finding(&self) -> Option<crate::MigrationFinding> {
        self.migration_finding
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
#[serde(deny_unknown_fields)]
pub struct SourceMapping {
    pub provenance: Provenance,
    pub construct: String,
    pub original_id: Option<String>,
    pub generated_id: String,
    pub generated_line: usize,
}

impl SourceMapping {
    /// The construct of a passage that's left as a `# TODO:` comment, in the block that
    /// `generated_id` names.
    pub const TODO: &'static str = "todo";
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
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
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
#[serde(deny_unknown_fields)]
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
    /// A schema for the dialogue, as a JSON manifest, when the import worked one out.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub schema: Option<String>,
    /// The variables that the game has to look after.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub variables: Vec<ImportedVariable>,
    /// The rest of the project, when the input was a whole one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub project: Option<ImportedProject>,
}

impl ImportReport {
    /// It changes when a field changes meaning or goes away.
    pub const FORMAT_VERSION: u32 = 2;

    /// Of an import that has made nothing yet.
    pub(crate) const fn empty(family: SourceFamily) -> Self {
        Self {
            format_version: Self::FORMAT_VERSION,
            family,
            status: ImportStatus::Invalid,
            files: Vec::new(),
            default_block: None,
            speakers: Vec::new(),
            items: Vec::new(),
            native_diagnostics: Vec::new(),
            schema: None,
            variables: Vec::new(),
            project: None,
        }
    }
}

/// Something said in a passage that's left to convert.
#[derive(Clone, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub struct UnconvertedText {
    pub provenance: Provenance,
    pub id: Option<String>,
    pub speaker: Option<String>,
    /// As it's written in the original, with its speaker.
    pub original: String,
    /// As Recite writes it, with a line's plural after `| `. Unknown when Recite can't read it.
    pub text: Option<String>,
}

/// A variable of the other tool's, which Recite's dialogue asks the game about instead.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
#[serde(deny_unknown_fields)]
pub struct ImportedVariable {
    pub name: String,
    pub original_name: String,
    pub starting_value: VariableValue,
    /// Whether text shows it.
    pub is_shown: bool,
    /// The conditions and effects that stand for it.
    pub functions: Vec<VariableFunction>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", content = "value", rename_all = "snake_case")]
pub enum VariableValue {
    Text(String),
    Integer(i64),
    /// As it's written.
    Float(String),
    Boolean(bool),
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
#[serde(deny_unknown_fields)]
pub struct VariableFunction {
    pub name: String,
    pub access: VariableAccess,
}

/// What a condition asks about a variable, or what an effect does to it.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VariableAccess {
    IsTrue,
    Is,
    Over,
    AtLeast,
    Under,
    AtMost,
    Set,
    Change,
}

/// What a project that Recite exported as JSON has besides its dialogue.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
#[serde(deny_unknown_fields)]
pub struct ImportedProject {
    /// The BCP 47 tag of the language the dialogue is written in.
    pub language: String,
    pub scenes: Vec<ImportedScene>,
    /// The schema manifest, as JSON.
    pub schema: Option<String>,
    pub catalogs: Vec<ImportedCatalog>,
    /// Export provenance persists through the project's original-names sidecar.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) original_names: Option<OriginalNames>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
#[serde(deny_unknown_fields)]
pub struct ImportedScene {
    pub id: String,
    pub title: Option<String>,
    pub block: String,
    pub participants: Vec<String>,
    pub presentation: Option<String>,
    pub cinematic_scene: Option<String>,
}

/// A language's translations as a PO catalogue.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
#[serde(deny_unknown_fields)]
pub struct ImportedCatalog {
    pub language: String,
    pub contents: String,
}

/// The Recite source generated from one input file.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
#[serde(deny_unknown_fields)]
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
