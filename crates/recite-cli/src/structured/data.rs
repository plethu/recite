use std::fs;
use std::path::Path;

use recite_core::{
    Diagnostic, DiagnosticRecord,
    po::{PotEntry, PotReference},
};
use recite_protocol::conversion::{Conversion, InvalidProject};
use serde::Serialize;

use super::operations::export::ScriptResult;
use crate::commands::prose::DiagnosticIndex;
use crate::error::CliError;
use crate::runtime_fixture::TraceDocument;
use crate::schema_inspection::{MachinePathProjection, machine_path};
use recite_protocol::ResultStatus;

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
    ScriptExport(ScriptResult),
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
    ExportInvalid(InvalidProject),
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

#[derive(Serialize)]
#[serde(untagged)]
pub(super) enum StructuredOutcome {
    Conversion(Conversion),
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

    pub(super) fn status(&self) -> ResultStatus {
        match self {
            Self::Success(_) => ResultStatus::Success,
            Self::ContentDiagnostics(_) => ResultStatus::ContentDiagnostics,
            Self::Conversion(conversion) => conversion.status(),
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
