//! `textDocument/formatting`: the parser's canonical layout as line edits.
//!
//! Each changed line is replaced whole, so the client keeps the cursor on lines that didn't
//! change. A document with errors gets no edits, because re-indenting broken nesting could change
//! its meaning; its diagnostics already say why.

use lsp_types::{Position, Range, TextEdit};
use recite_core::source_lines;
use recite_parser::format_source;

use crate::position::PositionEncoding;

pub(crate) fn formatting(path: &str, text: &str, encoding: PositionEncoding) -> Vec<TextEdit> {
    let Ok(formatted) = format_source(path, text) else {
        return Vec::new();
    };
    let lines: Vec<(&str, &str)> = source_lines(text).collect();
    formatted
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
        .collect()
}
