//! `fmt` in the structured protocol: the files formatted, those `--check` would format, and the
//! errors in files left alone.
use crate::args::FmtArgs;
use crate::commands::fmt::{FmtMode, format_files};
use crate::error::CliError;
use crate::schema_inspection::machine_path;
use crate::structured::data::{
    ContentDiagnosticData, FormatRecord, StructuredOutcome, SuccessData, diagnostic_records,
};

pub(super) fn run(args: &FmtArgs) -> Result<StructuredOutcome, CliError> {
    let report = format_files(&args.paths, FmtMode::of(args))?;
    let changed = report
        .changed
        .iter()
        .map(|path| machine_path(path))
        .collect();
    let (formatted, unformatted) = match report.mode {
        FmtMode::Write => (changed, Vec::new()),
        FmtMode::Check => (Vec::new(), changed),
    };
    let record = FormatRecord {
        diagnostics: diagnostic_records(&report.diagnostics)?,
        formatted,
        unformatted,
    };
    Ok(
        if record.diagnostics.is_empty() && record.unformatted.is_empty() {
            StructuredOutcome::success(SuccessData::Format(record))
        } else {
            StructuredOutcome::content_diagnostics(ContentDiagnosticData::Format(record))
        },
    )
}
