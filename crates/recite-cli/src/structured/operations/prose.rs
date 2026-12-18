//! `prose check` in the structured protocol: the findings and the fixes each one offers.
use crate::args::ProseCheckArgs;
use crate::commands::prose::check_prose;
use crate::error::CliError;
use crate::structured::data::{
    ContentDiagnosticData, ProseFixRecord, StructuredOutcome, SuccessData, diagnostic_records,
};

pub(super) fn check(args: &ProseCheckArgs) -> Result<StructuredOutcome, CliError> {
    let report = check_prose(&args.paths)?;
    let diagnostics = diagnostic_records(&report.diagnostics)?;
    let fixes = report
        .fixes
        .into_iter()
        .map(|(diagnostic, file, edit)| ProseFixRecord {
            diagnostic,
            file,
            start_byte: edit.range.start,
            end_byte: edit.range.end,
            replacement: edit.replacement,
        })
        .collect();
    Ok(if diagnostics.is_empty() {
        StructuredOutcome::success(SuccessData::ProseCheck { diagnostics, fixes })
    } else {
        StructuredOutcome::content_diagnostics(ContentDiagnosticData::ProseCheck {
            diagnostics,
            fixes,
        })
    })
}
