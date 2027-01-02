use crate::SourcePosition;
use crate::compiled::{
    CompiledSourceFile, CompiledSourceMapEntry, SourceFileIndex, SourceMapIndex,
};

use super::row_writer::RowWriter;

use super::source_files::{SOURCE_MAP_TABLE, SourceFiles, SourceFilesError};
use super::strings::StringBudget;
use super::{Envelope, EnvelopeError, Table, index, row_bytes, wire_size};

#[cfg(test)]
mod tests;

pub(super) const SOURCE_MAP_WIDTH: u32 = 20;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum SourceMapError {
    Table,
    Source,
    Position,
    Files(SourceFilesError),
    Envelope(EnvelopeError),
}

impl From<EnvelopeError> for SourceMapError {
    fn from(error: EnvelopeError) -> Self {
        Self::Envelope(error)
    }
}

#[derive(Debug, Eq, PartialEq)]
pub struct SourceMapEntryView<'a> {
    pub source_file: SourceFileIndex,
    pub file: &'a str,
    pub start: SourcePosition,
    pub end: Option<SourcePosition>,
}

#[derive(Debug)]
pub(super) struct SourceMap<'a> {
    table: Table<'a>,
    sources: SourceFiles<'a>,
}

impl<'a> SourceMap<'a> {
    pub(super) fn read(
        envelope: &Envelope<'a>,
        remaining: &mut StringBudget,
    ) -> Result<Self, SourceMapError> {
        let table = envelope
            .table(SOURCE_MAP_TABLE)
            .ok_or(SourceMapError::Table)?;
        if table.row_width != SOURCE_MAP_WIDTH {
            return Err(SourceMapError::Table);
        }
        let mut budget = *remaining;
        let sources = SourceFiles::read(envelope, &mut budget).map_err(SourceMapError::Files)?;
        let map = Self { table, sources };
        for ordinal in 0..map.len() {
            let span = map.get(SourceMapIndex::new(ordinal))?;
            check_order(span.start, span.end)?;
        }
        *remaining = budget;
        Ok(map)
    }

    pub(super) fn sources(&self) -> &SourceFiles<'a> {
        &self.sources
    }

    pub(super) fn len(&self) -> u32 {
        self.table.row_count
    }

    pub(super) fn get(
        &self,
        entry: SourceMapIndex,
    ) -> Result<SourceMapEntryView<'a>, SourceMapError> {
        let row = self
            .table
            .fixed_row::<{ SOURCE_MAP_WIDTH as usize }>(entry.as_u32())
            .ok_or(SourceMapError::Table)?;
        let words: &[[u8; 4]; 5] = row
            .as_chunks::<4>()
            .0
            .try_into()
            .map_err(|_| SourceMapError::Table)?;
        let [source, start_line, start_column, end_line, end_column] =
            words.map(u32::from_le_bytes);
        let source_file = SourceFileIndex::new(source);
        let file = self
            .sources
            .path(source_file)
            .ok_or(SourceMapError::Source)?;
        let start = position(start_line, start_column)?;
        let end = match (end_line, end_column) {
            (0, 0) => None,
            (line, column) => Some(position(line, column)?),
        };
        Ok(SourceMapEntryView {
            source_file,
            file,
            start,
            end,
        })
    }
}

fn position(line: u32, column: u32) -> Result<SourcePosition, SourceMapError> {
    SourcePosition::new(line, column).map_err(|_| SourceMapError::Position)
}

fn check_order(start: SourcePosition, end: Option<SourcePosition>) -> Result<(), SourceMapError> {
    if end.is_some_and(|end| end < start) {
        return Err(SourceMapError::Position);
    }
    Ok(())
}

pub(super) fn table_byte_len(count: usize) -> Result<usize, EnvelopeError> {
    index(row_bytes(wire_size(count)?, SOURCE_MAP_WIDTH)?)
}

#[cfg(test)]
pub(super) fn encode(
    entries: &[CompiledSourceMapEntry],
    sources: &[CompiledSourceFile],
) -> Result<Vec<u8>, SourceMapError> {
    super::row_writer::test_rows([table_byte_len(entries.len())?], |rows| {
        encode_into(entries, sources, &mut rows[0])
    })
    .map(|[rows]| rows)
}

pub(super) fn encode_into(
    entries: &[CompiledSourceMapEntry],
    sources: &[CompiledSourceFile],
    rows: &mut RowWriter<'_>,
) -> Result<(), SourceMapError> {
    for entry in entries {
        let source = entry.source_file.as_u32();
        let file = sources.get(index(source)?).ok_or(SourceMapError::Source)?;
        if entry.span.file != file.path {
            return Err(SourceMapError::Source);
        }
        let start = entry.span.start;
        let end = entry.span.end;
        check_order(start, end)?;
        let (end_line, end_column) = end.map_or((0, 0), |pos| (pos.line(), pos.column()));
        for value in [source, start.line(), start.column(), end_line, end_column] {
            rows.extend_from_slice(&value.to_le_bytes())?;
        }
    }
    Ok(())
}
