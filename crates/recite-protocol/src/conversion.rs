//! Conversion data, without CLI flags or filesystem operations.
use crate::{InvalidResponse, MachinePathProjection, ResultStatus, StructuredCommand};
use recite_core::DiagnosticRecord;
use recite_import::{ExportFamily, ExportItem, ExportOrigin, ImportReport, ImportStatus};
use serde::{Deserialize, Serialize};

#[derive(Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(untagged, deny_unknown_fields)]
pub enum Conversion {
    Import {
        report: Box<ImportReport>,
        // A preview has an explicit null project. A refused import omits the field.
        #[serde(deserialize_with = "Deserialize::deserialize")]
        project: Option<MachinePathProjection>,
    },
    RefusedImport {
        report: Box<ImportReport>,
    },
    Export(Box<ExportResult>),
    Invalid(InvalidProject),
}

#[derive(Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct InvalidProject {
    pub diagnostics: Vec<DiagnosticRecord>,
}

#[derive(Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct ExportResult {
    pub target: ExportFamily,
    pub source_root: MachinePathProjection,
    pub diagnostics: Vec<DiagnosticRecord>,
    pub report: ProjectReport,
    #[serde(flatten)]
    pub disposition: Disposition,
}

#[derive(Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProjectReport {
    pub format_version: u16,
    pub content_digest: String,
    pub files: Vec<FileReport>,
    pub game_files: Vec<String>,
    pub starts: Vec<String>,
    pub items: Vec<ExportItem>,
}

#[derive(Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FileReport {
    pub path: String,
    pub origins: Vec<ExportOrigin>,
}

#[derive(Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(tag = "outcome", rename_all = "snake_case")]
pub enum Disposition {
    Previewed {
        suggested_output: MachinePathProjection,
        write_command: String,
    },
    AwaitingAcceptance {
        suggested_output: MachinePathProjection,
        write_command: String,
    },
    Written {
        project: MachinePathProjection,
    },
}

impl ProjectReport {
    pub const FORMAT_VERSION: u16 = 1;
}

impl Conversion {
    pub fn status(&self) -> ResultStatus {
        match self {
            Self::Import { .. } => ResultStatus::Success,
            Self::Export(export)
                if !matches!(export.disposition, Disposition::AwaitingAcceptance { .. }) =>
            {
                ResultStatus::Success
            }
            Self::RefusedImport { .. } | Self::Invalid(_) | Self::Export(_) => {
                ResultStatus::ContentDiagnostics
            }
        }
    }

    pub fn validate(
        &self,
        command: StructuredCommand,
        status: ResultStatus,
    ) -> Result<(), InvalidResponse> {
        let valid = match self {
            Self::Import { report, .. } | Self::RefusedImport { report } => {
                command == StructuredCommand::Import
                    && report.format_version == ImportReport::FORMAT_VERSION
                    && matches!(
                        (report.status, status),
                        (ImportStatus::Complete, ResultStatus::Success)
                            | (ImportStatus::Partial, _)
                            | (ImportStatus::Invalid, ResultStatus::ContentDiagnostics)
                    )
            }
            Self::Export(export) => {
                command == StructuredCommand::Export
                    && export.report.format_version == ProjectReport::FORMAT_VERSION
                    && export.report.content_digest.len() == 64
                    && export
                        .report
                        .content_digest
                        .bytes()
                        .all(|byte| byte.is_ascii_hexdigit())
                    && (!matches!(export.disposition, Disposition::AwaitingAcceptance { .. })
                        || !export.report.items.is_empty())
            }
            Self::Invalid(_) => matches!(
                command,
                StructuredCommand::Import | StructuredCommand::Export
            ),
        };
        if valid && self.status() == status {
            Ok(())
        } else {
            Err(InvalidResponse)
        }
    }
}
