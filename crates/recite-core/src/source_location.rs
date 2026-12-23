use std::num::NonZeroU32;

use serde::{Deserialize, Serialize};

use crate::CoreValueError;

/// A 1-based position in an author-visible source file.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash, Ord, PartialOrd, Serialize, Deserialize)]
pub struct SourcePosition {
    line: NonZeroU32,
    column: NonZeroU32,
}

impl SourcePosition {
    /// The first column of the first line.
    pub const START: Self = Self {
        line: NonZeroU32::MIN,
        column: NonZeroU32::MIN,
    };

    pub const fn new(line: u32, column: u32) -> Result<Self, CoreValueError> {
        let Some(line) = NonZeroU32::new(line) else {
            return Err(CoreValueError::ZeroSourceLine);
        };
        let Some(column) = NonZeroU32::new(column) else {
            return Err(CoreValueError::ZeroSourceColumn);
        };

        Ok(Self { line, column })
    }

    /// Builds a position from a zero-based line index and Unicode scalar column offset. An index
    /// beyond the 1-based `u32` range saturates at `u32::MAX`.
    #[must_use]
    pub fn from_zero_based(line: usize, column: usize) -> Self {
        Self {
            line: one_based(line),
            column: one_based(column),
        }
    }

    #[must_use]
    pub const fn line(self) -> u32 {
        self.line.get()
    }

    #[must_use]
    pub const fn column(self) -> u32 {
        self.column.get()
    }
}

fn one_based(index: usize) -> NonZeroU32 {
    NonZeroU32::MIN.saturating_add(u32::try_from(index).unwrap_or(u32::MAX))
}

/// A span in a source file, suitable for diagnostics and editor surfaces.
///
/// `end`, when present, is inclusive: it is the position of the span's last character, so a span
/// over `asset` starts at `a` and ends at `t`. Every producer and renderer reads it that way.
#[derive(Clone, Debug, Eq, PartialEq, Hash, Serialize, Deserialize)]
pub struct SourceSpan {
    pub file: String,
    pub start: SourcePosition,
    pub end: Option<SourcePosition>,
}

impl SourceSpan {
    #[must_use]
    pub fn new(
        file: impl Into<String>,
        start: SourcePosition,
        end: Option<SourcePosition>,
    ) -> Self {
        Self {
            file: file.into(),
            start,
            end,
        }
    }

    #[must_use]
    pub fn point(file: impl Into<String>, position: SourcePosition) -> Self {
        Self::new(file, position, None)
    }
}

/// A span's positions without its file, kept beside an AST node that already names the file so
/// the parser does not copy the path for every field it records.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub struct SourceExtent {
    pub start: SourcePosition,
    /// Inclusive, as in [`SourceSpan`].
    pub end: Option<SourcePosition>,
}

impl SourceExtent {
    #[must_use]
    pub fn of(span: &SourceSpan) -> Self {
        Self {
            start: span.start,
            end: span.end,
        }
    }

    /// The span in `file`, for a diagnostic.
    #[must_use]
    pub fn in_file(self, file: impl Into<String>) -> SourceSpan {
        SourceSpan::new(file, self.start, self.end)
    }
}

/// Source lines as (content, terminator), recognizing LF, CRLF and CR.
/// Retains each terminator and includes the final empty line after a terminator.
pub fn source_lines(source: &str) -> impl Iterator<Item = (&str, &str)> {
    let mut remaining = Some(source);
    std::iter::from_fn(move || {
        let text = remaining.take()?;
        // CR and LF are ASCII, so matches always lie on UTF-8 boundaries.
        let Some(offset) = memchr::memchr2(b'\r', b'\n', text.as_bytes()) else {
            return Some((text, ""));
        };
        let width = 1 + usize::from(
            text.as_bytes()[offset] == b'\r' && text.as_bytes().get(offset + 1) == Some(&b'\n'),
        );
        let end = offset + width;
        remaining = Some(&text[end..]);
        Some((&text[..offset], &text[offset..end]))
    })
}

/// Return the byte boundary for a one-based line and Unicode scalar column.
/// The end of a line is valid for an exclusive edit range; terminators are
/// outside that line's editable columns.
#[must_use]
pub fn byte_offset_for_position(source: &str, position: SourcePosition) -> Option<usize> {
    let wanted_line = position.line();
    let wanted_scalar = usize::try_from(position.column().checked_sub(1)?).ok()?;
    let mut line_start = 0;
    for (index, (content, terminator)) in source_lines(source).enumerate() {
        if u32::try_from(index).ok()?.checked_add(1)? == wanted_line {
            return scalar_offset(content, wanted_scalar).map(|offset| line_start + offset);
        }
        line_start += content.len() + terminator.len();
    }
    None
}

pub(super) fn scalar_offset(line: &str, scalar_index: usize) -> Option<usize> {
    line.char_indices()
        .nth(scalar_index)
        .map(|(offset, _)| offset)
        .or_else(|| (line.chars().count() == scalar_index).then_some(line.len()))
}

pub(crate) fn position_for_byte_offset(source: &str, offset: usize) -> SourcePosition {
    let mut line = 0usize;
    let mut column = 0usize;
    for (index, character) in source.char_indices() {
        if index >= offset {
            break;
        }
        if character == '\n'
            || (character == '\r' && source.as_bytes().get(index + 1) != Some(&b'\n'))
        {
            line += 1;
            column = 0;
        } else {
            column += 1;
        }
    }

    SourcePosition::from_zero_based(line, column)
}

/// The byte offset of the last character in `range`, which an inclusive span end names; `None` for
/// an empty range.
pub(crate) fn last_character_offset(source: &str, range: &std::ops::Range<usize>) -> Option<usize> {
    let end = range.end.min(source.len());
    (range.start < end).then(|| {
        source[..end]
            .char_indices()
            .next_back()
            .map_or(range.start, |(index, _)| index.max(range.start))
    })
}

/// The inclusive span covering a byte range, or a point span for an empty range.
pub(crate) fn span_for_byte_range(
    file: &str,
    source: &str,
    range: std::ops::Range<usize>,
) -> SourceSpan {
    let start = position_for_byte_offset(source, range.start);
    let end = last_character_offset(source, &range)
        .map(|offset| position_for_byte_offset(source, offset));
    SourceSpan::new(file, start, end)
}

#[cfg(test)]
mod tests;
