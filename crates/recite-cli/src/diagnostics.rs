use std::io::Write;

use recite_core::{Diagnostic, DiagnosticCategory, DiagnosticRecord, has_errors};

use crate::{error::CliError, i18n::Messages};

#[cfg(test)]
mod tests;

mod excerpts;
mod human;
pub(crate) use human::{Subject, display_path, report_note, report_success};

/// Render human diagnostics in a rustc-like layout, then a one-line count.
pub(crate) fn report_diagnostics<'a>(
    writer: &mut dyn Write,
    messages: &Messages,
    diagnostics: impl Iterator<Item = &'a Diagnostic>,
) -> Result<usize, CliError> {
    report_diagnostics_in(writer, messages, diagnostics, None)
}

/// Like [`report_diagnostics`], with source excerpts read from `root`.
pub(crate) fn report_diagnostics_in<'a>(
    writer: &mut dyn Write,
    messages: &Messages,
    diagnostics: impl Iterator<Item = &'a Diagnostic>,
    root: Option<&std::path::Path>,
) -> Result<usize, CliError> {
    write_records(writer, messages, &diagnostic_records(diagnostics)?, root)
}

pub(crate) fn diagnostic_records<'a>(
    diagnostics: impl IntoIterator<Item = &'a Diagnostic>,
) -> Result<Vec<DiagnosticRecord>, CliError> {
    diagnostics
        .into_iter()
        .map(|diagnostic| {
            diagnostic
                .record()
                .map_err(|source| CliError::DiagnosticRendering {
                    source: source.to_string(),
                })
        })
        .collect()
}

/// Like [`report_diagnostics`], for diagnostics already in their record form.
pub(crate) fn report_records(
    writer: &mut dyn Write,
    messages: &Messages,
    records: &[DiagnosticRecord],
) -> Result<usize, CliError> {
    write_records(writer, messages, records, None)
}

fn write_records(
    writer: &mut dyn Write,
    messages: &Messages,
    records: &[DiagnosticRecord],
    root: Option<&std::path::Path>,
) -> Result<usize, CliError> {
    let paint = human::Paint::stderr();
    let mut summary = human::Summary::default();
    let mut excerpts = excerpts::Excerpts::new(records.iter().map(|record| &record.span));
    for record in records {
        let rendered =
            messages
                .render_diagnostic(record)
                .map_err(|source| CliError::DiagnosticRendering {
                    source: source.to_string(),
                })?;
        summary.count(record.severity, &record.span.file);
        human::write_diagnostic(
            writer,
            paint,
            record,
            &rendered,
            excerpts.line(&record.span, root),
        )?;
    }
    summary.write(writer, paint, messages)?;
    Ok(summary.total())
}

pub(crate) struct InputDiagnostics {
    pub(crate) parse_diagnostics: Vec<Diagnostic>,
    pub(crate) validation_diagnostics: Vec<Diagnostic>,
    /// How many source files were read, for the human success line.
    pub(crate) file_count: usize,
}

impl InputDiagnostics {
    pub(crate) fn into_all(self) -> Vec<Diagnostic> {
        self.parse_diagnostics
            .into_iter()
            .chain(self.validation_diagnostics)
            .collect()
    }
}

impl InputDiagnostics {
    /// Syntax errors, which block validation, or else the validation diagnostics in `category`.
    pub(crate) fn into_category(self, category: DiagnosticCategory) -> Vec<Diagnostic> {
        if !self.parse_diagnostics.is_empty() {
            return self.parse_diagnostics;
        }
        self.validation_diagnostics
            .into_iter()
            .filter(|diagnostic| diagnostic.code.category() == category)
            .collect()
    }
}

pub(crate) fn report_targeted_diagnostics(
    writer: &mut dyn Write,
    messages: &Messages,
    diagnostics: &InputDiagnostics,
    category: DiagnosticCategory,
) -> Result<(), CliError> {
    if !diagnostics.parse_diagnostics.is_empty() {
        report_diagnostics(writer, messages, diagnostics.parse_diagnostics.iter())?;
        return Err(CliError::Diagnostics);
    }

    let targeted = diagnostics
        .validation_diagnostics
        .iter()
        .filter(|diagnostic| diagnostic.code.category() == category)
        .collect::<Vec<_>>();
    if targeted.is_empty() {
        return report_success(writer, messages, Subject::Files(diagnostics.file_count));
    }

    let failed = has_errors(targeted.iter().copied());
    report_diagnostics(writer, messages, targeted.into_iter())?;
    if failed {
        return Err(CliError::Diagnostics);
    }
    Ok(())
}
