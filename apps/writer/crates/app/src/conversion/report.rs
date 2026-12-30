//! Read the reviewed data from the CLI's structured protocol.
use super::{Direction, Format, Readiness};
use recite_core::{DiagnosticRecord, SourceSpan};
use recite_import::{
    Action, ExportFamily, ExportIssue, ImportStatus, Location, Provenance, SourceFamily,
};
use recite_protocol::{
    ResultStatus,
    conversion::{Conversion, Disposition},
};
use recite_ui::UiCatalog;
use std::sync::Arc;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Exact,
    Partial,
    Invalid,
}

pub struct Finding {
    pub title: &'static str,
    pub location: String,
    pub message: String,
    pub next: String,
}

pub struct Review {
    pub format: Format,
    pub outcome: Outcome,
    pub findings: Vec<Finding>,
    pub files: Vec<String>,
    pub languages: Vec<String>,
    pub(super) data: Arc<Conversion>,
    pub(super) written: bool,
}

impl Review {
    pub fn readiness(&self) -> Option<Readiness> {
        self.data.readiness()
    }

    pub(crate) fn read(
        data: Conversion,
        status: ResultStatus,
        direction: Direction,
        selected: Option<Format>,
    ) -> Result<Self, String> {
        data.validate(direction.command(), status)
            .map_err(|_| incompatible())?;
        let catalogue = UiCatalog::load_default().ok();
        let mut findings = Vec::new();
        let mut files = Vec::new();
        let mut languages = Vec::new();
        let (format, outcome, written, diagnostics) = match &data {
            Conversion::Import { report, .. } | Conversion::RefusedImport { report, .. } => {
                let format = match report.family {
                    SourceFamily::Yarn => Format::Yarn,
                    SourceFamily::Ink => Format::Ink,
                    SourceFamily::Twee => Format::Twee,
                    SourceFamily::Articy => Format::Articy,
                    SourceFamily::Json => Format::Json,
                    SourceFamily::Csv => Format::Csv,
                    _ => return Err(incompatible()),
                };
                let outcome = match report.status {
                    ImportStatus::Complete => Outcome::Exact,
                    ImportStatus::Partial => Outcome::Partial,
                    ImportStatus::Invalid => Outcome::Invalid,
                    _ => return Err(incompatible()),
                };
                for item in &report.items {
                    let title = match item.action {
                        Action::ConvertedWithLoss => "Changed",
                        Action::Skipped => "Left out",
                        Action::Rejected => "Rejected",
                        Action::Unresolved => "Needs attention",
                        _ => return Err(incompatible()),
                    };
                    findings.push(detail(
                        title,
                        &item.diagnostic,
                        Some(provenance(&item.provenance)),
                        Some(&item.follow_up),
                        catalogue.as_ref(),
                    ));
                }
                files.extend(report.files.iter().map(|file| file.path.clone()));
                if let Some(project) = &report.project {
                    languages.extend(
                        project
                            .catalogs
                            .iter()
                            .map(|catalog| catalog.language.clone()),
                    );
                }
                let written = matches!(
                    &data,
                    Conversion::Import {
                        project: Some(_),
                        ..
                    }
                );
                (format, outcome, written, &report.native_diagnostics)
            }
            Conversion::Export(export) => {
                let format = match export.target {
                    ExportFamily::Ink => Format::Ink,
                    ExportFamily::Json => Format::Json,
                    ExportFamily::Twee => Format::Twee,
                    ExportFamily::Yarn => Format::Yarn,
                    _ => return Err(incompatible()),
                };
                let report = &export.report;
                for item in &report.items {
                    let title = match item.issue {
                        ExportIssue::Changed => "Changed",
                        ExportIssue::LeftOut => "Left out",
                        _ => return Err(incompatible()),
                    };
                    findings.push(detail(
                        title,
                        &item.diagnostic,
                        None,
                        None,
                        catalogue.as_ref(),
                    ));
                }
                files.extend(report.files.iter().map(|file| file.path.clone()));
                files.extend(report.game_files.iter().cloned());
                let outcome = if report.items.is_empty() {
                    Outcome::Exact
                } else {
                    Outcome::Partial
                };
                let written = matches!(export.disposition, Disposition::Written { .. });
                (format, outcome, written, &export.diagnostics)
            }
            Conversion::Invalid(failure) => (
                selected.ok_or_else(incompatible)?,
                Outcome::Invalid,
                false,
                &failure.diagnostics,
            ),
        };
        if selected.is_some_and(|selected| selected != format) {
            return Err(incompatible());
        }
        for diagnostic in diagnostics {
            findings.push(detail(
                "Validation",
                diagnostic,
                None,
                None,
                catalogue.as_ref(),
            ));
        }
        Ok(Self {
            format,
            outcome,
            findings,
            files,
            languages,
            written,
            data: Arc::new(data),
        })
    }
}

fn detail(
    title: &'static str,
    record: &DiagnosticRecord,
    location: Option<String>,
    next: Option<&str>,
    catalogue: Option<&UiCatalog>,
) -> Finding {
    let rendered = catalogue.and_then(|catalogue| catalogue.render_diagnostic(record).ok());
    let message = record
        .message_or(rendered.as_ref().map(|text| text.primary_text.as_str()))
        .map_or_else(|| record.code.to_string(), str::to_owned);
    let next = next
        .filter(|text| !text.is_empty())
        .map(str::to_owned)
        .or_else(|| rendered.and_then(|text| text.help))
        .unwrap_or_else(|| "Review this location in the source project before proceeding.".into());
    Finding {
        title,
        location: location.unwrap_or_else(|| span_label(&record.span)),
        message,
        next,
    }
}

fn provenance(source: &Provenance) -> String {
    let file = &source.file;
    match &source.location {
        Location::Text { span } => span_label(span),
        Location::Json { pointer } => format!("{file} · {pointer}"),
        Location::Csv { row, column, .. } => format!("{file} · row {row}, column {column}"),
        _ => file.clone(),
    }
}

fn span_label(span: &SourceSpan) -> String {
    format!(
        "{} · line {}, column {}",
        span.file,
        span.start.line(),
        span.start.column()
    )
}

pub(super) fn incompatible() -> String {
    "Recite returned a report Writer cannot read. Install a compatible Recite CLI and retry.".into()
}

#[cfg(test)]
mod tests;
