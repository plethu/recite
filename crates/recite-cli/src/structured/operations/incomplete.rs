use recite_core::Diagnostic;
use recite_protocol::conversion::InvalidProject;

use crate::error::CliError;
use crate::structured::data::{ContentDiagnosticData, FormatRecord, diagnostic_records};
use crate::structured::errors::ErrorOperation;

/// The project's unreadable files as the content diagnostics of the command that needed them, or
/// `None` for an operation that has none.
pub(super) fn content_diagnostics(
    operation: ErrorOperation,
    diagnostics: &[Diagnostic],
) -> Result<Option<ContentDiagnosticData>, CliError> {
    let diagnostics = diagnostic_records(diagnostics)?;
    Ok(match operation {
        ErrorOperation::Validate => Some(ContentDiagnosticData::Validate { diagnostics }),
        ErrorOperation::CheckProse => Some(ContentDiagnosticData::ProseCheck {
            diagnostics,
            fixes: Vec::new(),
        }),
        ErrorOperation::Format => Some(ContentDiagnosticData::Format(FormatRecord {
            diagnostics,
            formatted: Vec::new(),
            unformatted: Vec::new(),
        })),
        ErrorOperation::Compile => Some(ContentDiagnosticData::Compile { diagnostics }),
        ErrorOperation::Extract => Some(ContentDiagnosticData::Extract { diagnostics }),
        ErrorOperation::RenameBlock => Some(ContentDiagnosticData::BlockRename { diagnostics }),
        ErrorOperation::Export => Some(ContentDiagnosticData::ExportInvalid(InvalidProject {
            diagnostics,
        })),
        _ => None,
    })
}
