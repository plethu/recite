//! `textDocument/formatting`: the parser's canonical layout as line edits.
//!
//! Each changed line is replaced whole, so the client keeps the cursor on lines that didn't
//! change. A document with errors gets no edits, because re-indenting broken nesting could change
//! its meaning; its diagnostics already say why.

use lsp_types::{Position, Range, TextEdit};
use recite_core::{Indent, source_lines};
use recite_parser::{FormatError, format_source};

use crate::position::PositionEncoding;

/// The formatter refused its own output, which is a formatter defect.
pub(crate) struct FormatterRefused;

pub(crate) fn formatting(
    path: &str,
    text: &str,
    indent: Indent,
    encoding: PositionEncoding,
) -> Result<Vec<TextEdit>, FormatterRefused> {
    let formatted = match format_source(path, text, indent) {
        Ok(formatted) => formatted,
        Err(FormatError::Malformed(_)) => return Ok(Vec::new()),
        Err(_) => return Err(FormatterRefused),
    };
    let lines: Vec<(&str, &str)> = source_lines(text).collect();
    Ok(formatted
        .changes()
        .iter()
        .filter_map(|change| {
            let (line, newline) = lines.get(usize::try_from(change.line).ok()?)?;
            let end = if newline.is_empty() {
                Position::new(change.line, encoding.len(line))
            } else {
                Position::new(change.line + 1, 0)
            };
            Some(TextEdit {
                range: Range::new(Position::new(change.line, 0), end),
                new_text: change.replacement.clone().unwrap_or_default(),
            })
        })
        .collect())
}
