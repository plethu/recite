use std::{ops::Range, slice};

use crate::compiled::{CompiledMetadataEntry, MetadataIndex, SourceMapIndex};
use crate::{ScalarValue, Value};

use super::row_writer::RowWriter;

mod output;

use super::block_speaker::SPEAKER_TABLE;
use super::scalar::{self, SCALAR_LEN, SCALAR_WIDTH, ScalarError, ScalarView};
use super::source_files::SOURCE_MAP_TABLE;
use super::strings::{BodyPool, StringBudget, append_body_string};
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
pub(super) struct MetadataRows<'a> {
    pool: BodyPool<'a>,
    entries: Table<'a>,
    scalars: &'a [[u8; SCALAR_LEN]],
}

#[derive(Debug)]
pub(super) struct MetadataView<'a> {
    pub(super) key: &'a str,
    pub(super) source_map: Option<SourceMapIndex>,
    pub(super) value: MetadataValueView<'a>,
}

#[derive(Debug)]
pub(super) enum MetadataValueView<'a> {
    Scalar(ScalarView<'a>),
    Array(ScalarArray<'a>),
}

#[derive(Clone, Copy, Debug)]
pub(super) struct ScalarArray<'a> {
    pool: BodyPool<'a>,
    rows: &'a [[u8; SCALAR_LEN]],
}

impl<'a> ScalarArray<'a> {
    pub(super) fn iter(
        &self,
    ) -> impl ExactSizeIterator<Item = Result<ScalarView<'a>, ScalarError>> + Clone + use<'a> {
        let pool = self.pool;
        self.rows.iter().map(move |row| scalar::read(pool, row))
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

impl<'a> MetadataRows<'a> {
    pub(super) fn read(
        envelope: &Envelope<'a>,
        remaining: &mut StringBudget,
    ) -> Result<Self, MetadataError> {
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
            pool: envelope.body_pool(),
            entries,
            scalars: scalar_rows,
        };
        let mut budget = *remaining;
        rows.validate(source_map_count, scalars.row_count, &mut budget)?;
        *remaining = budget;
        Ok(rows)
    }

    fn validate(
        &self,
        source_map_count: u32,
        scalar_count: u32,
        remaining: &mut StringBudget,
    ) -> Result<(), MetadataError> {
        let mut next = 0;
        for ordinal in 0..self.entries.row_count {
            let row = self.row::<true>(MetadataIndex::new(ordinal))?;
            if row.scalars.start != next || row.scalars.end > scalar_count {
                return Err(MetadataError::ScalarRange);
            }
            next = row.scalars.end;
            validate_source_map(row.source_map, source_map_count)?;
            remaining
                .charge(row.key)
                .ok_or(MetadataError::StringBudget)?;
        }
        if next != scalar_count {
            return Err(MetadataError::ScalarRange);
        }
        for row in self.scalars {
            if let ScalarView::String(value) =
                scalar::read(self.pool, row).map_err(MetadataError::Scalar)?
            {
                remaining.charge(value).ok_or(MetadataError::StringBudget)?;
            }
        }
        Ok(())
    }

    #[inline(always)]
    fn row<const VALIDATE: bool>(
        &self,
        entry: MetadataIndex,
    ) -> Result<MetadataRow<'a>, MetadataError> {
        let bytes = self
            .entries
            .fixed_row::<{ METADATA_WIDTH as usize }>(entry.as_u32())
            .ok_or(MetadataError::Table)?;
        self.decode::<VALIDATE>(bytes)
    }

    #[inline(always)]
    fn decode<const VALIDATE: bool>(
        &self,
        bytes: &[u8; METADATA_WIDTH as usize],
    ) -> Result<MetadataRow<'a>, MetadataError> {
        let words: &[[u8; 4]; 6] = bytes
            .as_chunks::<4>()
            .0
            .try_into()
            .map_err(|_| MetadataError::Table)?;
        let [offset, len, source_map, tag, start, count] = words.map(u32::from_le_bytes);
        let key = if VALIDATE {
            self.pool
                .get(offset, len)
                .filter(|key| !key.is_empty())
                .ok_or(MetadataError::Key)?
        } else {
            self.pool.validated(offset, len)
        };
        let kind = match tag {
            SCALAR if !VALIDATE || count == 1 => ValueKind::Scalar,
            SCALAR => return Err(MetadataError::ScalarRange),
            ARRAY => ValueKind::Array,
            _ => return Err(MetadataError::Tag),
        };
        let end = if VALIDATE {
            start.checked_add(count).ok_or(MetadataError::ScalarRange)?
        } else {
            start + count
        };
        Ok(MetadataRow {
            key,
            source_map: (source_map != NO_SOURCE_MAP).then_some(SourceMapIndex::new(source_map)),
            kind,
            scalars: start..end,
        })
    }

    pub(super) fn len(&self) -> u32 {
        self.entries.row_count
    }

    #[inline(always)]
    pub(super) fn get(&self, entry: MetadataIndex) -> Result<MetadataView<'a>, MetadataError> {
        let row = self.row::<false>(entry)?;
        let value = match row.kind {
            ValueKind::Scalar => {
                let bytes = self
                    .scalars
                    .get(index(row.scalars.start)?)
                    .ok_or(MetadataError::ScalarRange)?;
                MetadataValueView::Scalar(scalar::validated(self.pool, bytes))
            }
            ValueKind::Array => {
                let rows = self
                    .scalars
                    .get(index(row.scalars.start)?..index(row.scalars.end)?)
                    .ok_or(MetadataError::ScalarRange)?;
                MetadataValueView::Array(ScalarArray {
                    pool: self.pool,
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

pub(super) fn encode_into(
    entries: &[CompiledMetadataEntry],
    source_map_count: u32,
    pool: &mut String,
    pool_offset: u32,
    tables: &mut [RowWriter<'_>; 2],
) -> Result<(), MetadataError> {
    let [metadata, scalar_rows] = tables;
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
            metadata.extend_from_slice(&append_body_string(pool, pool_offset, &entry.key)?)?;
            for word in [source_map, tag, start, count] {
                metadata.extend_from_slice(&word.to_le_bytes())?;
            }
            for value in values {
                scalar_rows.extend_from_slice(
                    &scalar::encode(value, pool, pool_offset).map_err(MetadataError::Scalar)?,
                )?;
            }
            start = add_size(start, count)?;
        }
        Ok(())
    })();
    if result.is_err() {
        pool.truncate(initial_len);
    }
    result?;
    Ok(())
}

fn value_parts(value: &Value) -> (u32, &[ScalarValue]) {
    match value {
        Value::Scalar(value) => (SCALAR, slice::from_ref(value)),
        Value::Array(values) => (ARRAY, values),
    }
}
