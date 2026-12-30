use std::{ops::Range, slice};

use crate::compiled::{CompiledMetadataEntry, MetadataIndex, SourceMapIndex};
use crate::{ScalarValue, Value};

use super::block_speaker::SPEAKER_TABLE;
use super::scalar::{self, SCALAR_LEN, SCALAR_WIDTH, ScalarError, ScalarView};
use super::source_files::SOURCE_MAP_TABLE;
use super::strings::append_body_string;
use super::{Envelope, EnvelopeError, Table, add_size, index, row_bytes, wire_size};

#[cfg(test)]
mod tests;

pub(super) const METADATA_TABLE: usize = SPEAKER_TABLE + 1;
pub(super) const METADATA_SCALARS_TABLE: usize = METADATA_TABLE + 1;
const METADATA_WIDTH: u32 = 24;
pub(super) const METADATA_WIDTHS: [u32; 2] = [METADATA_WIDTH, SCALAR_WIDTH];
const NO_SOURCE_MAP: u32 = u32::MAX;
const SCALAR: u32 = 0;
const ARRAY: u32 = 1;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum MetadataError {
    Table,
    Key,
    SourceMap,
    Tag,
    ScalarRange,
    StringBudget,
    Scalar(ScalarError),
    Envelope(EnvelopeError),
}

impl From<EnvelopeError> for MetadataError {
    fn from(error: EnvelopeError) -> Self {
        Self::Envelope(error)
    }
}

#[derive(Debug)]
pub(super) struct MetadataRows<'a, 'envelope> {
    envelope: &'envelope Envelope<'a>,
    entries: Table<'a>,
    scalars: &'a [[u8; SCALAR_LEN]],
}

#[derive(Debug)]
pub(super) struct MetadataView<'a, 'envelope> {
    pub(super) key: &'a str,
    pub(super) source_map: Option<SourceMapIndex>,
    pub(super) value: MetadataValueView<'a, 'envelope>,
}

#[derive(Debug)]
pub(super) enum MetadataValueView<'a, 'envelope> {
    Scalar(ScalarView<'a>),
    Array(ScalarArray<'a, 'envelope>),
}

#[derive(Debug)]
pub(super) struct ScalarArray<'a, 'envelope> {
    envelope: &'envelope Envelope<'a>,
    rows: &'a [[u8; SCALAR_LEN]],
}

impl<'a> ScalarArray<'a, '_> {
    pub(super) fn iter(
        &self,
    ) -> impl ExactSizeIterator<Item = Result<ScalarView<'a>, ScalarError>> + '_ {
        self.rows.iter().map(|row| scalar::read(self.envelope, row))
    }
}

struct MetadataRow<'a> {
    key: &'a str,
    source_map: Option<SourceMapIndex>,
    kind: ValueKind,
    scalars: Range<u32>,
}

enum ValueKind {
    Scalar,
    Array,
}

impl<'a, 'envelope> MetadataRows<'a, 'envelope> {
    pub(super) fn read(envelope: &'envelope Envelope<'a>) -> Result<Self, MetadataError> {
        let entries = envelope.table(METADATA_TABLE).ok_or(MetadataError::Table)?;
        let scalars = envelope
            .table(METADATA_SCALARS_TABLE)
            .ok_or(MetadataError::Table)?;
        if [entries.row_width, scalars.row_width] != METADATA_WIDTHS {
            return Err(MetadataError::Table);
        }
        let source_map_count = envelope
            .table(SOURCE_MAP_TABLE)
            .ok_or(MetadataError::Table)?
            .row_count;
        let (scalar_rows, _) = scalars.rows.as_chunks::<SCALAR_LEN>();
        let rows = Self {
            envelope,
            entries,
            scalars: scalar_rows,
        };
        rows.validate(source_map_count, scalars.row_count)?;
        Ok(rows)
    }

    fn validate(&self, source_map_count: u32, scalar_count: u32) -> Result<(), MetadataError> {
        let mut next = 0;
        // Overlapping key and scalar references share one budget across both tables.
        let mut remaining = self.envelope.body_strings.len();
        for ordinal in 0..self.entries.row_count {
            let row = self.row(MetadataIndex::new(ordinal))?;
            if row.scalars.start != next || row.scalars.end > scalar_count {
                return Err(MetadataError::ScalarRange);
            }
            next = row.scalars.end;
            validate_source_map(row.source_map, source_map_count)?;
            charge_string(row.key, &mut remaining)?;
        }
        if next != scalar_count {
            return Err(MetadataError::ScalarRange);
        }
        for row in self.scalars {
            if let ScalarView::String(value) =
                scalar::read(self.envelope, row).map_err(MetadataError::Scalar)?
            {
                charge_string(value, &mut remaining)?;
            }
        }
        Ok(())
    }

    fn row(&self, entry: MetadataIndex) -> Result<MetadataRow<'a>, MetadataError> {
        let bytes = self
            .entries
            .row(entry.as_u32())
            .ok_or(MetadataError::Table)?;
        let words: &[[u8; 4]; 6] = bytes
            .as_chunks::<4>()
            .0
            .try_into()
            .map_err(|_| MetadataError::Table)?;
        let [offset, len, source_map, tag, start, count] = words.map(u32::from_le_bytes);
        let key = self
            .envelope
            .body_string(offset, len)
            .filter(|key| !key.is_empty())
            .ok_or(MetadataError::Key)?;
        let kind = match tag {
            SCALAR if count == 1 => ValueKind::Scalar,
            SCALAR => return Err(MetadataError::ScalarRange),
            ARRAY => ValueKind::Array,
            _ => return Err(MetadataError::Tag),
        };
        let end = start.checked_add(count).ok_or(MetadataError::ScalarRange)?;
        Ok(MetadataRow {
            key,
            source_map: (source_map != NO_SOURCE_MAP).then_some(SourceMapIndex::new(source_map)),
            kind,
            scalars: start..end,
        })
    }

    pub(super) fn get(
        &self,
        entry: MetadataIndex,
    ) -> Result<MetadataView<'a, 'envelope>, MetadataError> {
        let row = self.row(entry)?;
        let value = match row.kind {
            ValueKind::Scalar => {
                let bytes = self
                    .scalars
                    .get(index(row.scalars.start)?)
                    .ok_or(MetadataError::ScalarRange)?;
                MetadataValueView::Scalar(
                    scalar::read(self.envelope, bytes).map_err(MetadataError::Scalar)?,
                )
            }
            ValueKind::Array => {
                let rows = self
                    .scalars
                    .get(index(row.scalars.start)?..index(row.scalars.end)?)
                    .ok_or(MetadataError::ScalarRange)?;
                MetadataValueView::Array(ScalarArray {
                    envelope: self.envelope,
                    rows,
                })
            }
        };
        Ok(MetadataView {
            key: row.key,
            source_map: row.source_map,
            value,
        })
    }
}

fn charge_string(value: &str, remaining: &mut usize) -> Result<(), MetadataError> {
    *remaining = remaining
        .checked_sub(value.len())
        .ok_or(MetadataError::StringBudget)?;
    Ok(())
}

fn validate_source_map(
    source_map: Option<SourceMapIndex>,
    count: u32,
) -> Result<(), MetadataError> {
    if source_map.is_some_and(|source_map| source_map.as_u32() >= count) {
        return Err(MetadataError::SourceMap);
    }
    Ok(())
}

pub(super) fn table_byte_lengths(
    entries: &[CompiledMetadataEntry],
) -> Result<[usize; 2], EnvelopeError> {
    let scalars = entries.iter().try_fold(0, |count, entry| {
        add_size(count, wire_size(value_parts(&entry.value).1.len())?)
    })?;
    Ok([
        index(row_bytes(wire_size(entries.len())?, METADATA_WIDTH)?)?,
        index(row_bytes(scalars, SCALAR_WIDTH)?)?,
    ])
}

pub(super) fn encode(
    entries: &[CompiledMetadataEntry],
    source_map_count: u32,
    pool: &mut String,
    pool_offset: u32,
) -> Result<[Vec<u8>; 2], MetadataError> {
    let mut tables = [Vec::new(), Vec::new()];
    for (table, len) in tables.iter_mut().zip(table_byte_lengths(entries)?) {
        table
            .try_reserve_exact(len)
            .map_err(|_| EnvelopeError::Allocation)?;
    }
    let [metadata, scalar_rows] = &mut tables;
    let initial_len = pool.len();
    let result = (|| {
        let mut start = 0;
        for entry in entries {
            if entry.key.is_empty() {
                return Err(MetadataError::Key);
            }
            validate_source_map(entry.source_map, source_map_count)?;
            let source_map = entry
                .source_map
                .map_or(NO_SOURCE_MAP, SourceMapIndex::as_u32);
            let (tag, values) = value_parts(&entry.value);
            let count = wire_size(values.len())?;
            metadata.extend_from_slice(&append_body_string(pool, pool_offset, &entry.key)?);
            for word in [source_map, tag, start, count] {
                metadata.extend_from_slice(&word.to_le_bytes());
            }
            for value in values {
                scalar_rows.extend_from_slice(
                    &scalar::encode(value, pool, pool_offset).map_err(MetadataError::Scalar)?,
                );
            }
            start = add_size(start, count)?;
        }
        Ok(())
    })();
    if result.is_err() {
        pool.truncate(initial_len);
    }
    result?;
    Ok(tables)
}

fn value_parts(value: &Value) -> (u32, &[ScalarValue]) {
    match value {
        Value::Scalar(value) => (SCALAR, slice::from_ref(value)),
        Value::Array(values) => (ARRAY, values),
    }
}
