//! Problems with a document, for the import's report.
use recite_core::{SourcePosition, SourceSpan};

use crate::diagnostics::{ImportIssue, item};
use crate::{ImportError, ImportItem, Location, Provenance};

/// Problems with the document, by where they are in it.
pub(super) struct Findings<'a> {
    pub(super) file: &'a str,
    pub(super) items: Vec<ImportItem>,
}

impl Findings<'_> {
    pub(super) fn add(
        &mut self,
        issue: ImportIssue,
        pointer: &str,
        detail: &str,
    ) -> Result<(), ImportError> {
        let (location, detail) = if pointer.is_empty() {
            (Location::Document, detail.to_owned())
        } else {
            let location = Location::Json {
                pointer: pointer.to_owned(),
            };
            (location, format!("{detail} ({pointer})"))
        };
        self.push(issue, location, &detail)
    }

    pub(super) fn invalid(&mut self, pointer: &str, detail: &str) -> Result<(), ImportError> {
        self.add(ImportIssue::Invalid, pointer, detail)
    }

    pub(super) fn malformed(&mut self, error: &serde_json::Error) -> Result<(), ImportError> {
        let line = u32::try_from(error.line()).map_err(|_| ImportError::PositionOverflow)?;
        let column = u32::try_from(error.column()).map_err(|_| ImportError::PositionOverflow)?;
        let position = SourcePosition::new(line.max(1), column.max(1))?;
        let location = Location::Text {
            span: SourceSpan::point(self.file, position),
        };
        self.push(ImportIssue::Invalid, location, &error.to_string())
    }

    fn push(
        &mut self,
        issue: ImportIssue,
        location: Location,
        detail: &str,
    ) -> Result<(), ImportError> {
        let provenance = Provenance {
            file: self.file.to_owned(),
            location,
            record_key: "document".to_owned(),
        };
        self.items.push(item(issue, provenance, "project", detail)?);
        Ok(())
    }
}
