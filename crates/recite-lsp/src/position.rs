use lsp_types::{InitializeParams, Position, PositionEncodingKind, Range};
use recite_compiler::authoring::{DocumentSnapshot, SourceRange};
use recite_core::{SourceLineIndex, SourcePosition, SourceSpan, source_lines};

/// What an LSP position's `character` counts within a line, agreed with the client at initialize.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) enum PositionEncoding {
    /// Bytes of UTF-8, as Neovim, Helix and Zed store text.
    Utf8,
    /// UTF-16 code units: LSP's default, which every client supports.
    #[default]
    Utf16,
}

impl PositionEncoding {
    /// UTF-8 when the client offers it, so positions need no conversion through UTF-16; otherwise
    /// UTF-16, which a client may assume even without listing it.
    pub(crate) fn negotiate(params: &InitializeParams) -> Self {
        let offers_utf8 = params
            .capabilities
            .general
            .as_ref()
            .and_then(|general| general.position_encodings.as_ref())
            .is_some_and(|encodings| encodings.contains(&PositionEncodingKind::UTF8));
        if offers_utf8 { Self::Utf8 } else { Self::Utf16 }
    }

    pub(crate) fn kind(self) -> PositionEncodingKind {
        match self {
            Self::Utf8 => PositionEncodingKind::UTF8,
            Self::Utf16 => PositionEncodingKind::UTF16,
        }
    }

    /// Units `character` takes in this encoding.
    fn units(self, character: char) -> u32 {
        let units = match self {
            Self::Utf8 => character.len_utf8(),
            Self::Utf16 => character.len_utf16(),
        };
        // A character is at most four units in either encoding.
        u32::try_from(units).unwrap_or(u32::MAX)
    }

    /// Units `text` takes in this encoding, saturating for implausibly long lines.
    pub(crate) fn len(self, text: &str) -> u32 {
        let units = match self {
            Self::Utf8 => text.len(),
            Self::Utf16 => text.encode_utf16().count(),
        };
        u32::try_from(units).unwrap_or(u32::MAX)
    }

    /// Units before one-based scalar `column` of `line`.
    fn offset_for_scalar_column(self, line: &str, column: u32) -> u32 {
        let scalar_prefix_len = usize::try_from(column.saturating_sub(1)).unwrap_or(usize::MAX);
        line.chars()
            .take(scalar_prefix_len)
            .fold(0_u32, |total, character| {
                total.saturating_add(self.units(character))
            })
    }

    /// The one-based scalar column at `character` units into `line`. A position inside a
    /// character's units snaps to that character.
    fn scalar_column_for_offset(self, line: &str, character: u32) -> Option<u32> {
        let mut units = 0_u32;
        let mut scalar = 1_u32;
        for value in line.chars() {
            if units == character {
                return Some(scalar);
            }
            let next = units.saturating_add(self.units(value));
            if character < next {
                return Some(scalar);
            }
            units = next;
            scalar = scalar.saturating_add(1);
        }
        (units == character).then_some(scalar)
    }
}

/// The byte offset in `text` of an LSP position, with LF, CRLF and CR all ending a line. A
/// position past the end of its line clamps to the line's end; one inside a character's units
/// names no byte boundary.
pub(crate) fn byte_offset(
    text: &str,
    position: Position,
    encoding: PositionEncoding,
) -> Option<usize> {
    let mut start = 0;
    let mut lines = source_lines(text);
    for _ in 0..position.line {
        let (content, terminator) = lines.next()?;
        start += content.len() + terminator.len();
    }
    let (line, _) = lines.next()?;
    let mut units = 0_u32;
    for (offset, character) in line.char_indices() {
        if units == position.character {
            return Some(start + offset);
        }
        units = units.saturating_add(encoding.units(character));
        if units > position.character {
            return None;
        }
    }
    Some(start + line.len())
}

/// The LSP range of a byte range of the indexed text, or `None` if either end is not on a
/// character boundary.
pub(crate) fn byte_range_to_lsp(
    index: &SourceLineIndex,
    range: std::ops::Range<usize>,
    encoding: PositionEncoding,
) -> Option<Range> {
    let start = index.position_for_byte_offset(range.start)?;
    let end = index.position_for_byte_offset(range.end)?;
    source_range_to_lsp(index, SourceRange::new(start, end), encoding)
}

/// From the start of `text` to the end of its last line.
pub(crate) fn whole_text_range(text: &str, encoding: PositionEncoding) -> Range {
    let (line, (content, _)) = source_lines(text)
        .enumerate()
        .last()
        .unwrap_or((0, ("", "")));
    Range {
        start: Position::new(0, 0),
        // LSP positions are u32; a longer document ends at the furthest one it can name.
        end: Position::new(
            u32::try_from(line).unwrap_or(u32::MAX),
            encoding.len(content),
        ),
    }
}

pub(crate) fn span_to_range(text: &str, span: &SourceSpan, encoding: PositionEncoding) -> Range {
    DocumentLines::new(text, encoding).span_to_range(span)
}

pub(crate) fn document_span_to_range(
    document: &DocumentSnapshot,
    span: &SourceSpan,
    encoding: PositionEncoding,
) -> Range {
    DocumentLines::from_document(document, encoding).span_to_range(span)
}

pub(crate) fn source_range_to_lsp(
    text: &SourceLineIndex,
    range: SourceRange,
    encoding: PositionEncoding,
) -> Option<Range> {
    let start = exact_source_position_to_lsp(text, range.start(), encoding)?;
    let end = exact_source_position_to_lsp(text, range.end(), encoding)?;
    (start <= end).then_some(Range { start, end })
}

fn exact_source_position_to_lsp(
    text: &SourceLineIndex,
    position: SourcePosition,
    encoding: PositionEncoding,
) -> Option<Position> {
    let line_index = usize::try_from(position.line().checked_sub(1)?).ok()?;
    let raw_line = text.line(line_index)?;
    let line = raw_line.trim_suffix('\r');
    let scalar_column = usize::try_from(position.column().checked_sub(1)?).ok()?;
    if scalar_column > line.chars().count() {
        return None;
    }
    let character = line
        .chars()
        .take(scalar_column)
        .try_fold(0_u32, |total, character| {
            total.checked_add(encoding.units(character))
        })?;
    Some(Position::new(position.line().checked_sub(1)?, character))
}

/// A cursor inside a character's units snaps to that character.
pub(crate) fn indexed_lsp_position_to_source(
    index: &SourceLineIndex,
    position: Position,
    encoding: PositionEncoding,
) -> Option<SourcePosition> {
    let line = index.line(usize::try_from(position.line).ok()?)?;
    let line = line.trim_suffix('\r');
    let column = encoding.scalar_column_for_offset(line, position.character)?;
    SourcePosition::new(position.line.saturating_add(1), column).ok()
}

pub(crate) struct DocumentLines<'a> {
    lines: LineStorage<'a>,
    encoding: PositionEncoding,
}

enum LineStorage<'a> {
    Collected(Vec<&'a str>),
    Indexed(&'a SourceLineIndex),
}

impl<'a> DocumentLines<'a> {
    pub(crate) fn new(text: &'a str, encoding: PositionEncoding) -> Self {
        let lines = source_lines(text).map(|(content, _)| content).collect();

        Self {
            lines: LineStorage::Collected(lines),
            encoding,
        }
    }

    fn from_document(document: &'a DocumentSnapshot, encoding: PositionEncoding) -> Self {
        Self {
            lines: LineStorage::Indexed(document.source_index()),
            encoding,
        }
    }

    pub(crate) fn span_to_range(&self, span: &SourceSpan) -> Range {
        let start = self.source_position_to_lsp(span.start);
        let end = span
            .end
            .map(|position| self.source_position_to_lsp(self.advance_inclusive_end(position)))
            .unwrap_or(start);
        Range { start, end }
    }

    /// From the first character of one-based line `first` to the end of line `last`, without
    /// either line's leading indentation when `trim_start` is set.
    pub(crate) fn lines_range(&self, first: u32, last: u32, trim_start: bool) -> Range {
        let first = first.saturating_sub(1).min(self.last_line_index());
        let last = last.saturating_sub(1).min(self.last_line_index());
        let start_line = self.line(first);
        let indent = if trim_start {
            self.encoding
                .len(&start_line[..start_line.len() - start_line.trim_start().len()])
        } else {
            0
        };
        Range {
            start: Position::new(first, indent),
            end: Position::new(last, self.encoding.len(self.line(last))),
        }
    }

    fn source_position_to_lsp(&self, position: SourcePosition) -> Position {
        let line_index = position
            .line()
            .saturating_sub(1)
            .min(self.last_line_index());
        let character = self
            .encoding
            .offset_for_scalar_column(self.line(line_index), position.column());
        Position {
            line: line_index,
            character,
        }
    }

    fn advance_inclusive_end(&self, position: SourcePosition) -> SourcePosition {
        let line_index = position
            .line()
            .saturating_sub(1)
            .min(self.last_line_index());
        let line = self.line(line_index);
        let scalar_count = u32::try_from(line.chars().count()).unwrap_or(u32::MAX);
        let next_column = position
            .column()
            .saturating_add(1)
            .min(scalar_count.saturating_add(1));

        SourcePosition::new(line_index.saturating_add(1), next_column).unwrap_or(position)
    }

    fn last_line_index(&self) -> u32 {
        let line_count = match &self.lines {
            LineStorage::Collected(lines) => lines.len(),
            LineStorage::Indexed(source) => source.line_count(),
        };
        u32::try_from(line_count.saturating_sub(1)).unwrap_or(u32::MAX)
    }

    fn line(&self, index: u32) -> &'a str {
        let line = usize::try_from(index)
            .ok()
            .and_then(|index| match &self.lines {
                LineStorage::Collected(lines) => lines.get(index).copied(),
                LineStorage::Indexed(source) => {
                    source.line(index).map(|line| line.trim_suffix('\r'))
                }
            });
        line.unwrap_or("")
    }
}

#[cfg(test)]
mod tests;
