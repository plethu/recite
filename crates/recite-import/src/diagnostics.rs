use recite_core::diagnostic_contracts::{arguments, import as import_contracts};
use recite_core::{DiagnosticSeverity, SourcePosition, SourceSpan};

use crate::{Action, ImportError, ImportItem, Location, Provenance};

/// The kinds of import finding, each with its own diagnostic contract.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum ImportIssue {
    Invalid,
    Unsupported,
    Loss,
}

pub(super) fn item(
    issue: ImportIssue,
    provenance: Provenance,
    construct: &str,
    detail: impl Into<String>,
) -> Result<ImportItem, ImportError> {
    let detail = detail.into();
    let (contract, severity, action, follow_up) = match issue {
        ImportIssue::Invalid => (
            &import_contracts::INVALID,
            DiagnosticSeverity::Error,
            Action::Rejected,
            "Correct the input or mapping and inspect again.",
        ),
        ImportIssue::Loss => (
            &import_contracts::LOSS,
            DiagnosticSeverity::Warning,
            Action::ConvertedWithLoss,
            "Review the generated source against the original behavior.",
        ),
        ImportIssue::Unsupported => (
            &import_contracts::UNSUPPORTED,
            DiagnosticSeverity::Warning,
            Action::Skipped,
            "Migrate this construct manually before using the generated source.",
        ),
    };
    let span = match &provenance.location {
        Location::Text { span } => span.clone(),
        _ => SourceSpan::point(&provenance.file, SourcePosition::START),
    };
    let diagnostic = contract
        .diagnostic(severity, detail.clone(), span, arguments::Detail { detail })
        .record()?;
    Ok(ImportItem {
        diagnostic,
        provenance,
        construct: construct.to_owned(),
        action,
        migration_finding: None,
        follow_up: follow_up.to_owned(),
    })
}
