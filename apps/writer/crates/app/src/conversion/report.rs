//! Read the reviewed data from the CLI's structured protocol.
use super::{Direction, Format};
use recite_core::{DiagnosticRecord, SourceSpan};
use recite_ui::UiCatalog;
use serde_json::Value;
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
    pub(super) data: Arc<Value>,
    pub(super) written: bool,
}

impl Review {
    pub(crate) fn read(
        mut data: Value,
        direction: Direction,
        selected: Option<Format>,
    ) -> Result<Self, String> {
        let success = match data["status"].as_str() {
            Some("success") => true,
            Some("content_diagnostics") => false,
            _ => return Err(incompatible()),
        };
        let data = data.get_mut("data").ok_or_else(incompatible)?.take();
        let report = &data["report"];
        let importing = direction == Direction::Import;
        let expected_version = if importing { 2 } else { 1 };
        let wire_format = if importing {
            &report["family"]
        } else {
            &data["target"]
        };
        let format = if report.is_null() && !success {
            selected.ok_or_else(incompatible)?
        } else {
            if report["format_version"] != expected_version {
                return Err(incompatible());
            }
            if !importing
                && !report["content_digest"].as_str().is_some_and(|digest| {
                    digest.len() == 64 && digest.bytes().all(|byte| byte.is_ascii_hexdigit())
                })
            {
                return Err(incompatible());
            }
            let detected = Format::from_wire(wire_format.as_str().ok_or_else(incompatible)?)
                .ok_or_else(incompatible)?;
            if selected.is_some_and(|selected| selected != detected) {
                return Err(incompatible());
            }
            detected
        };
        let items = if report.is_null() {
            &[][..]
        } else {
            report["items"].as_array().ok_or_else(incompatible)?
        };
        let outcome = if importing {
            match report["status"].as_str() {
                Some("complete") if success => Outcome::Exact,
                Some("partial") => Outcome::Partial,
                Some("invalid") | None if !success => Outcome::Invalid,
                _ => return Err(incompatible()),
            }
        } else if data["outcome"] == "awaiting_acceptance" {
            Outcome::Partial
        } else if !success {
            Outcome::Invalid
        } else if items.is_empty() {
            Outcome::Exact
        } else {
            Outcome::Partial
        };
        let catalogue = UiCatalog::load_default().ok();
        let mut findings = items
            .iter()
            .map(|item| finding(item, direction, catalogue.as_ref()))
            .collect::<Result<Vec<_>, _>>()?;
        let diagnostics = if importing && !report.is_null() {
            &report["native_diagnostics"]
        } else {
            &data["diagnostics"]
        };
        if let Some(diagnostics) = diagnostics.as_array() {
            for diagnostic in diagnostics {
                findings.push(detail(
                    "Validation",
                    diagnostic,
                    None,
                    None,
                    catalogue.as_ref(),
                )?);
            }
        }
        let files = report["files"]
            .as_array()
            .into_iter()
            .flatten()
            .chain(report["game_files"].as_array().into_iter().flatten())
            .map(|file| {
                file.as_str()
                    .or_else(|| file["path"].as_str())
                    .map(str::to_owned)
                    .ok_or_else(incompatible)
            })
            .collect::<Result<_, _>>()?;
        let languages = report["project"]["catalogs"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|catalogue| catalogue["language"].as_str().map(str::to_owned))
            .collect();
        Ok(Self {
            format,
            outcome,
            findings,
            files,
            languages,
            written: success
                && data["project"].is_object()
                && (importing || data["outcome"] == "written"),
            data: Arc::new(data),
        })
    }
}

fn finding(
    item: &Value,
    direction: Direction,
    catalogue: Option<&UiCatalog>,
) -> Result<Finding, String> {
    let title = match (
        direction,
        item["action"].as_str().or_else(|| item["issue"].as_str()),
    ) {
        (Direction::Import, Some("converted_with_loss")) | (Direction::Export, Some("changed")) => {
            "Changed"
        }
        (Direction::Import, Some("skipped")) | (Direction::Export, Some("left_out")) => "Left out",
        (Direction::Import, Some("rejected")) => "Rejected",
        (Direction::Import, Some("unresolved")) => "Needs attention",
        _ => return Err(incompatible()),
    };
    detail(
        title,
        &item["diagnostic"],
        item.get("provenance").map(provenance),
        item["follow_up"].as_str(),
        catalogue,
    )
}

fn detail(
    title: &'static str,
    value: &Value,
    location: Option<String>,
    next: Option<&str>,
    catalogue: Option<&UiCatalog>,
) -> Result<Finding, String> {
    let record: DiagnosticRecord =
        serde_json::from_value(value.clone()).map_err(|_| incompatible())?;
    let rendered = catalogue.and_then(|catalogue| catalogue.render_diagnostic(&record).ok());
    let message = record
        .message_or(rendered.as_ref().map(|text| text.primary_text.as_str()))
        .map_or_else(|| record.code.to_string(), str::to_owned);
    let next = next
        .filter(|text| !text.is_empty())
        .map(str::to_owned)
        .or_else(|| rendered.and_then(|text| text.help))
        .unwrap_or_else(|| "Review this location in the source project before proceeding.".into());
    Ok(Finding {
        title,
        location: location.unwrap_or_else(|| span_label(&record.span)),
        message,
        next,
    })
}

fn provenance(value: &Value) -> String {
    let file = value["file"].as_str().unwrap_or("Source");
    let location = &value["location"];
    match location["kind"].as_str() {
        Some("text") => serde_json::from_value::<SourceSpan>(location["span"].clone())
            .map_or_else(|_| file.to_owned(), |span| span_label(&span)),
        Some("json") => format!("{} · {}", file, location["pointer"].as_str().unwrap_or("/")),
        Some("csv") => format!(
            "{file} · row {}, column {}",
            location["row"], location["column"]
        ),
        _ => file.to_owned(),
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
