use recite_core::{SourcePosition, SourceSpan, source_lines};

#[derive(Clone, Copy, Debug)]
pub(crate) struct LogicalLine<'a> {
    pub(crate) number: u32,
    pub(crate) text: &'a str,
    pub(crate) newline: &'a str,
}

impl<'a> LogicalLine<'a> {
    pub(crate) fn content_without_newline(self) -> &'a str {
        self.text
    }

    pub(crate) fn indent_len(self) -> usize {
        indent_len(self.content_without_newline())
    }

    pub(crate) fn indentation(self) -> &'a str {
        &self.text[..self.indent_len()]
    }

    pub(crate) fn trimmed_content(self) -> &'a str {
        &self.text[self.indent_len()..]
    }
}

pub(crate) struct LogicalLines<'a> {
    source: &'a str,
    offset: usize,
    number: u32,
}

impl<'a> LogicalLines<'a> {
    pub(crate) fn new(source: &'a str) -> Self {
        Self::starting_at(source, 1)
    }

    pub(crate) fn starting_at(source: &'a str, number: u32) -> Self {
        Self {
            source,
            offset: 0,
            number,
        }
    }
}

impl<'a> Iterator for LogicalLines<'a> {
    type Item = LogicalLine<'a>;

    fn next(&mut self) -> Option<Self::Item> {
        if self.offset >= self.source.len() {
            return None;
        }

        let remaining = &self.source[self.offset..];
        let (line_text, newline) = source_lines(remaining).next()?;
        let advance = line_text.len() + newline.len();

        let line = LogicalLine {
            number: self.number,
            text: line_text,
            newline,
        };
        self.offset += advance;
        self.number += 1;

        Some(line)
    }
}

pub(crate) fn indent_len(content: &str) -> usize {
    content.len() - content.trim_start_matches([' ', '\t']).len()
}

pub(crate) fn span_for_line(path: &str, line: u32, column: usize) -> SourceSpan {
    SourceSpan::point(path, position(line, column))
}

pub(crate) fn span_for_text(path: &str, line: u32, column: usize, text: &str) -> SourceSpan {
    if text.is_empty() {
        return span_for_line(path, line, column);
    }

    let end_column = column
        .saturating_add(text.chars().count())
        .saturating_sub(1);
    SourceSpan::new(
        path,
        position(line, column),
        Some(position(line, end_column)),
    )
}

/// Converts the parser's 1-based line and column counters.
fn position(line: u32, column: usize) -> SourcePosition {
    SourcePosition::from_zero_based(line.saturating_sub(1) as usize, column.saturating_sub(1))
}
