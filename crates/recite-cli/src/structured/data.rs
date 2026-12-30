use crate::structured::sequence::RecordSequence;
use std::fs;
use std::path::Path;

use recite_core::{
    Diagnostic, DiagnosticRecord,
    po::{PotEntry, PotReference},
};
use recite_import::ImportReport;
use serde::Serialize;

use super::command::StructuredCommand;
use super::errors::StructuredError;
use super::operations::export::{ExportResult, ScriptResult};
use crate::commands::prose::DiagnosticIndex;
use crate::error::CliError;
use crate::runtime_fixture::TraceDocument;
use crate::schema_inspection::{MachinePathProjection, machine_path};

#[derive(Serialize)]
pub(super) struct StartedRecord<'a> {
    pub(super) version: u16,
    pub(super) sequence: RecordSequence,
    pub(super) event: &'static str,
    pub(super) command: StructuredCommand,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) invocation_id: Option<&'a str>,
}

#[derive(Serialize)]
pub(super) struct ResultRecord {
    pub(super) version: u16,
    pub(super) sequence: RecordSequence,
    pub(super) event: &'static str,
    pub(super) command: StructuredCommand,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) invocation_id: Option<String>,
    pub(super) status: ResultStatus,
    pub(super) exit_code: u8,
    pub(super) data: CommandData,
}

#[derive(Serialize)]
pub(super) struct ErrorRecord {
    pub(super) version: u16,
    pub(super) sequence: RecordSequence,
    pub(super) event: &'static str,
    pub(super) command: StructuredCommand,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) invocation_id: Option<String>,
    pub(super) status: ErrorStatus,
    pub(super) exit_code: u8,
    pub(super) error: StructuredError,
}

#[derive(Serialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum ErrorStatus {
    Failure,
}

#[derive(Serialize)]
#[serde(untagged)]
pub(super) enum CommandData {
    Success(Box<SuccessData>),
    ContentDiagnostics(ContentDiagnosticData),
}

/// Successful command payloads. Each output phase has its own variant, so a
/// successful compile always has an artifact and extract cannot expose both
/// an artifact and catalog entries.
#[derive(Serialize)]
#[serde(untagged)]
pub(super) enum SuccessData {
    Validate {
        diagnostics: Vec<DiagnosticRecord>,
    },
    ProseCheck {
        diagnostics: Vec<DiagnosticRecord>,
        fixes: Vec<ProseFixRecord>,
    },
    Format(FormatRecord),
    Compile {
        diagnostics: Vec<DiagnosticRecord>,
        artifact: ArtifactMetadata,
    },
    ExportSchema {
        diagnostics: Vec<DiagnosticRecord>,
        artifact: ArtifactMetadata,
    },
    ExtractArtifact {
        diagnostics: Vec<DiagnosticRecord>,
        artifact: ArtifactMetadata,
    },
    ExtractEntries {
        diagnostics: Vec<DiagnosticRecord>,
        entries: Vec<CatalogEntry>,
    },
    Runtime {
        trace: TraceDocument,
    },
    BlockRename {
        from: String,
        to: String,
        /// Every file the rename rewrote.
        edited: Vec<MachinePathProjection>,
    },
    Export(ExportResult),
    ScriptExport(ScriptResult),
    Import {
        report: Box<ImportReport>,
        /// The project folder, when `--output` wrote one.
        project: Option<MachinePathProjection>,
    },
}

/// Content failures are still successful protocol operations: diagnostics are
/// returned in `command.result` with exit code 1 instead of `command.error`.
#[derive(Serialize)]
#[serde(untagged)]
pub(super) enum ContentDiagnosticData {
    Validate {
        diagnostics: Vec<DiagnosticRecord>,
    },
    ProseCheck {
        diagnostics: Vec<DiagnosticRecord>,
        fixes: Vec<ProseFixRecord>,
    },
    /// Files with errors were left alone, or `--check` found files to format.
    Format(FormatRecord),
    Compile {
        diagnostics: Vec<DiagnosticRecord>,
    },
    ExportSchema {
        diagnostics: Vec<DiagnosticRecord>,
    },
    Extract {
        diagnostics: Vec<DiagnosticRecord>,
    },
    BlockRename {
        diagnostics: Vec<DiagnosticRecord>,
    },
    /// The schema given with `--schema` is invalid, so nothing was imported.
    ImportSchema {
        diagnostics: Vec<DiagnosticRecord>,
    },
    Export(Box<ExportResult>),
    ExportInvalid {
        diagnostics: Vec<DiagnosticRecord>,
    },
    /// The import is invalid, or partial without `--accept-partial`; nothing was written.
    Import {
        report: Box<ImportReport>,
    },
}

#[derive(Serialize)]
pub(super) struct FormatRecord {
    /// Errors in files that were left alone.
    pub(super) diagnostics: Vec<DiagnosticRecord>,
    /// Files rewritten in the canonical layout.
    pub(super) formatted: Vec<MachinePathProjection>,
    /// Files not in the canonical layout that `--check` left alone.
    pub(super) unformatted: Vec<MachinePathProjection>,
}

#[derive(Clone, Copy, Debug, Serialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum ResultStatus {
    Success,
    ContentDiagnostics,
}

impl ResultStatus {
    pub(super) const fn exit_code(self) -> u8 {
        match self {
            Self::Success => 0,
            Self::ContentDiagnostics => 1,
        }
    }
}

pub(super) enum StructuredOutcome {
    Success(Box<SuccessData>),
    ContentDiagnostics(ContentDiagnosticData),
}

impl StructuredOutcome {
    pub(super) fn success(data: SuccessData) -> Self {
        Self::Success(Box::new(data))
    }

    pub(super) fn content_diagnostics(data: ContentDiagnosticData) -> Self {
        Self::ContentDiagnostics(data)
    }

    pub(super) const fn exit_code(&self) -> u8 {
        match self {
            Self::Success(_) => 0,
            Self::ContentDiagnostics(_) => 1,
        }
    }

    pub(super) fn into_parts(self) -> (ResultStatus, CommandData) {
        match self {
            Self::Success(data) => (ResultStatus::Success, CommandData::Success(data)),
            Self::ContentDiagnostics(data) => (
                ResultStatus::ContentDiagnostics,
                CommandData::ContentDiagnostics(data),
            ),
        }
    }
}

#[derive(Serialize)]
pub(crate) struct ArtifactMetadata {
    pub(crate) path: MachinePathProjection,
    pub(crate) size_bytes: u64,
}

pub(crate) fn artifact_metadata(path: &Path) -> Result<ArtifactMetadata, CliError> {
    let size_bytes = fs::metadata(path)
        .map_err(|source| CliError::AssetMetadata {
            path: path.to_owned(),
            source,
        })?
        .len();
    Ok(ArtifactMetadata {
        path: machine_path(path),
        size_bytes,
    })
}

/// A safe replacement offered for one prose diagnostic. Byte offsets index
/// the UTF-8 source file; applying the edit changes prose only.
#[derive(Serialize)]
pub(super) struct ProseFixRecord {
    pub(super) diagnostic: DiagnosticIndex,
    pub(super) file: String,
    pub(super) start_byte: usize,
    pub(super) end_byte: usize,
    pub(super) replacement: String,
}

#[derive(Serialize)]
pub(super) struct CatalogEntry {
    pub(super) context: String,
    pub(super) source_text: String,
    pub(super) plural_source_text: Option<String>,
    pub(super) comments: Vec<String>,
    pub(super) reference: Option<CatalogReference>,
}

impl From<&PotEntry> for CatalogEntry {
    fn from(entry: &PotEntry) -> Self {
        Self {
            context: entry.context.clone(),
            source_text: entry.source_text.clone(),
            plural_source_text: entry.plural_source_text.clone(),
            comments: entry.comments.clone(),
            reference: entry.reference.as_ref().map(CatalogReference::from),
        }
    }
}

#[derive(Serialize)]
pub(super) struct CatalogReference {
    pub(super) file: String,
    pub(super) line: u32,
    pub(super) column: u32,
}

impl From<&PotReference> for CatalogReference {
    fn from(reference: &PotReference) -> Self {
        Self {
            file: reference.file.clone(),
            line: reference.line,
            column: reference.column,
        }
    }
}

pub(crate) fn diagnostic_records(
    diagnostics: &[Diagnostic],
) -> Result<Vec<DiagnosticRecord>, CliError> {
    diagnostics
        .iter()
        .map(|diagnostic| {
            diagnostic
                .record()
                .map_err(|source| CliError::DiagnosticRendering {
                    source: source.to_string(),
                })
        })
        .collect()
}
