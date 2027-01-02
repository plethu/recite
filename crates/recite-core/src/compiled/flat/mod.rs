use std::str;

mod argument;
mod asset;
mod availability_reason;
mod block_speaker;
mod condition;
mod effect;
mod identity;
mod interpolation;
mod lookup;
mod materialize;
mod metadata;
mod row_writer;
mod scalar;
mod scene;
mod scene_header;
mod schema;
mod source_files;
mod source_map;
mod statements;
mod strings;
mod text_rows;
pub mod views;

pub use asset::{
    FlatAssetError, FlatDialogue, encode_compiled_dialogue, encode_compiled_dialogue_under,
};
pub use scene_header::CompiledAssetHeaderView;

#[cfg(test)]
mod tests;

const MAGIC: &[u8; 8] = b"RECITEF\0";
const VERSION: u32 = 1;
const SUPPORTED_FEATURES: u32 = 0;
const PREFIX_LEN: usize = 40;
const ENTRY_LEN: usize = 16;
const MAX_TABLES: usize = 64;
const TABLE_ALIGNMENT: u32 = 8;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum EnvelopeError {
    Schema,
    Prefix,
    Version(u32),
    Features,
    Directory,
    Table,
    Padding,
    Pool,
    Size,
    FileSize,
    Allocation,
}

#[derive(Debug)]
pub(super) struct Envelope<'a> {
    bytes: &'a [u8],
    directory: &'a [[u8; ENTRY_LEN]],
    pub(super) pool_offset: u32,
    pub(super) body_strings: &'a str,
    pub(super) header_strings: &'a str,
}

#[derive(Debug, Eq, PartialEq)]
pub(super) struct Table<'a> {
    pub(super) rows: &'a [u8],
    pub(super) row_count: u32,
    pub(super) row_width: u32,
}

// A schema supplies widths in wire order. The ordinal is each table's identity.
impl<'a> Envelope<'a> {
    pub(super) fn read(bytes: &'a [u8], row_widths: &[u32]) -> Result<Self, EnvelopeError> {
        let (envelope, tail) = Self::read_prefix(bytes, row_widths)?;
        if !tail.is_empty() {
            return Err(EnvelopeError::Pool);
        }
        Ok(envelope)
    }

    pub(super) fn read_prefix(
        bytes: &'a [u8],
        row_widths: &[u32],
    ) -> Result<(Self, &'a [u8]), EnvelopeError> {
        let count = table_count(row_widths)?;
        wire_size(bytes.len()).map_err(|_| EnvelopeError::FileSize)?;
        let prefix = bytes.get(..PREFIX_LEN).ok_or(EnvelopeError::Prefix)?;
        if !prefix.starts_with(MAGIC) || !prefix.ends_with(&[0; 8]) {
            return Err(EnvelopeError::Prefix);
        }
        let version = word(prefix, 8).ok_or(EnvelopeError::Prefix)?;
        if version != VERSION {
            return Err(EnvelopeError::Version(version));
        }
        let features = word(prefix, 12).ok_or(EnvelopeError::Prefix)?;
        if features & !SUPPORTED_FEATURES != 0 {
            return Err(EnvelopeError::Features);
        }
        if word(prefix, 16) != Some(count) {
            return Err(EnvelopeError::Directory);
        }

        let pool_offset = word(prefix, 20).ok_or(EnvelopeError::Prefix)?;
        let pool_len = word(prefix, 24).ok_or(EnvelopeError::Prefix)?;
        let header_offset = word(prefix, 28).ok_or(EnvelopeError::Prefix)?;
        let file_len = add_size(pool_offset, pool_len)?;
        let end = usize::try_from(file_len).map_err(|_| EnvelopeError::Size)?;
        let (bytes, tail) = bytes.split_at_checked(end).ok_or(EnvelopeError::Pool)?;

        let directory_end = PREFIX_LEN + row_widths.len() * ENTRY_LEN;
        let directory = bytes
            .get(PREFIX_LEN..directory_end)
            .ok_or(EnvelopeError::Directory)?
            .as_chunks::<ENTRY_LEN>()
            .0;
        let mut cursor = wire_size(directory_end)?;
        for (entry_bytes, &width) in directory.iter().zip(row_widths) {
            let entry = DirectoryEntry::read(entry_bytes).ok_or(EnvelopeError::Directory)?;
            let offset = aligned_table_start(cursor)?;
            if entry.offset != offset
                || entry.width != width
                || entry.len != row_bytes(entry.count, width)?
            {
                return Err(EnvelopeError::Table);
            }
            let padding = file_range(bytes, cursor, offset).ok_or(EnvelopeError::Table)?;
            if padding.iter().any(|&byte| byte != 0) {
                return Err(EnvelopeError::Padding);
            }
            cursor = entry.end()?;
            if cursor > file_len {
                return Err(EnvelopeError::Table);
            }
        }

        if pool_offset != cursor {
            return Err(EnvelopeError::Pool);
        }
        let body = file_range(bytes, pool_offset, header_offset).ok_or(EnvelopeError::Pool)?;
        let header = file_range(bytes, header_offset, file_len).ok_or(EnvelopeError::Pool)?;
        let envelope = Self {
            bytes,
            directory,
            pool_offset,
            body_strings: str::from_utf8(body).map_err(|_| EnvelopeError::Pool)?,
            header_strings: str::from_utf8(header).map_err(|_| EnvelopeError::Pool)?,
        };
        Ok((envelope, tail))
    }

    pub(super) fn table(&self, table_index: usize) -> Option<Table<'a>> {
        let entry = DirectoryEntry::read(self.directory.get(table_index)?)?;
        let rows = file_range(self.bytes, entry.offset, entry.end().ok()?)?;
        Some(Table {
            rows,
            row_count: entry.count,
            row_width: entry.width,
        })
    }
}

pub(super) fn write(
    row_widths: &[u32],
    tables: &[&[u8]],
    body_strings: &str,
    header_strings: &str,
) -> Result<Vec<u8>, EnvelopeError> {
    let mut output = plan_output(
        row_widths,
        tables.iter().map(|rows| rows.len()),
        body_strings.len(),
        header_strings.len(),
    )?;
    {
        let rows = output.rows::<MAX_TABLES>()?;
        for (mut row, bytes) in rows.into_iter().zip(tables) {
            row.extend_from_slice(bytes)?;
        }
    }
    Ok(output.finish(body_strings, header_strings))
}

pub(super) struct PlannedOutput {
    bytes: Vec<u8>,
    entries: [DirectoryEntry; MAX_TABLES],
    count: usize,
    pub(super) pool_offset: u32,
}

pub(super) fn plan_output(
    row_widths: &[u32],
    table_lengths: impl ExactSizeIterator<Item = usize>,
    body_len: usize,
    header_len: usize,
) -> Result<PlannedOutput, EnvelopeError> {
    let mut entries = [DirectoryEntry::default(); MAX_TABLES];
    let pool_offset = layout(row_widths, table_lengths, &mut entries)?;
    let count = wire_size(row_widths.len())?;
    let header_offset = add_size(pool_offset, wire_size(body_len)?)?;
    let file_len = add_size(header_offset, wire_size(header_len)?)?;
    let pool_len = file_len - pool_offset;
    let mut bytes = Vec::new();
    bytes
        .try_reserve_exact(index(file_len)?)
        .map_err(|_| EnvelopeError::Allocation)?;
    bytes.extend_from_slice(MAGIC);
    for value in [
        VERSION,
        0, // No optional features in this payload.
        count,
        pool_offset,
        pool_len,
        header_offset,
        0,
        0,
    ] {
        bytes.extend_from_slice(&value.to_le_bytes());
    }
    for entry in &entries[..row_widths.len()] {
        for value in [entry.offset, entry.len, entry.count, entry.width] {
            bytes.extend_from_slice(&value.to_le_bytes());
        }
    }
    bytes.resize(index(pool_offset)?, 0);
    Ok(PlannedOutput {
        bytes,
        entries,
        count: row_widths.len(),
        pool_offset,
    })
}

impl PlannedOutput {
    fn rows<const N: usize>(&mut self) -> Result<[row_writer::RowWriter<'_>; N], EnvelopeError> {
        if N < self.count {
            return Err(EnvelopeError::Schema);
        }
        let mut offset = PREFIX_LEN + self.count * ENTRY_LEN;
        let mut bytes = self.bytes.get_mut(offset..).ok_or(EnvelopeError::Table)?;
        let entries = &self.entries[..self.count];
        let mut rows: [row_writer::RowWriter<'_>; N] = std::array::from_fn(|_| Default::default());
        for (entry, row) in entries.iter().zip(&mut rows) {
            let start = index(entry.offset)?;
            let (_, rest) = bytes
                .split_at_mut_checked(start - offset)
                .ok_or(EnvelopeError::Table)?;
            let (table, rest) = rest
                .split_at_mut_checked(index(entry.len)?)
                .ok_or(EnvelopeError::Table)?;
            *row = row_writer::RowWriter::new(table);
            bytes = rest;
            offset = index(entry.end()?)?;
        }
        Ok(rows)
    }

    pub(super) fn finish(mut self, body_strings: &str, header_strings: &str) -> Vec<u8> {
        self.bytes.extend_from_slice(body_strings.as_bytes());
        self.bytes.extend_from_slice(header_strings.as_bytes());
        self.bytes
    }
}

pub(super) fn checked_range(start: u32, len: u32, count: u32) -> Option<std::ops::Range<u32>> {
    let end = start.checked_add(len)?;
    (end <= count).then_some(start..end)
}

#[cfg(test)]
pub(super) fn body_pool_offset(
    row_widths: &[u32],
    table_byte_lengths: &[usize],
) -> Result<u32, EnvelopeError> {
    layout(
        row_widths,
        table_byte_lengths.iter().copied(),
        &mut [DirectoryEntry::default(); MAX_TABLES],
    )
}

fn layout(
    row_widths: &[u32],
    table_byte_lengths: impl ExactSizeIterator<Item = usize>,
    entries: &mut [DirectoryEntry; MAX_TABLES],
) -> Result<u32, EnvelopeError> {
    table_count(row_widths)?;
    if table_byte_lengths.len() != row_widths.len() {
        return Err(EnvelopeError::Directory);
    }

    let mut cursor = wire_size(PREFIX_LEN + row_widths.len() * ENTRY_LEN)?;
    for (entry, (byte_len, &width)) in entries.iter_mut().zip(table_byte_lengths.zip(row_widths)) {
        let len = wire_size(byte_len)?;
        if !len.is_multiple_of(width) {
            return Err(EnvelopeError::Table);
        }
        *entry = DirectoryEntry {
            offset: aligned_table_start(cursor)?,
            len,
            count: len / width,
            width,
        };
        cursor = entry.end()?;
    }
    Ok(cursor)
}

impl<'a> Table<'a> {
    #[inline]
    fn fixed_row<const N: usize>(&self, row_index: u32) -> Option<&'a [u8; N]> {
        debug_assert_eq!(self.row_width as usize, N);
        self.rows.as_chunks::<N>().0.get(index(row_index).ok()?)
    }

    pub(super) fn row(&self, row_index: u32) -> Option<&'a [u8]> {
        if row_index >= self.row_count || self.row_width == 0 {
            return None;
        }
        let start = row_index.checked_mul(self.row_width)?;
        let end = start.checked_add(self.row_width)?;
        file_range(self.rows, start, end)
    }
}

#[derive(Clone, Copy, Default)]
struct DirectoryEntry {
    offset: u32,
    len: u32,
    count: u32,
    width: u32,
}

impl DirectoryEntry {
    fn read(bytes: &[u8]) -> Option<Self> {
        Some(Self {
            offset: word(bytes, 0)?,
            len: word(bytes, 4)?,
            count: word(bytes, 8)?,
            width: word(bytes, 12)?,
        })
    }

    fn end(self) -> Result<u32, EnvelopeError> {
        add_size(self.offset, self.len)
    }
}

fn table_count(row_widths: &[u32]) -> Result<u32, EnvelopeError> {
    if row_widths.len() > MAX_TABLES || row_widths.contains(&0) {
        return Err(EnvelopeError::Schema);
    }
    wire_size(row_widths.len())
}

fn word(bytes: &[u8], offset: usize) -> Option<u32> {
    Some(u32::from_le_bytes(*bytes.get(offset..)?.first_chunk()?))
}

fn file_range(bytes: &[u8], start: u32, end: u32) -> Option<&[u8]> {
    bytes.get(index(start).ok()?..index(end).ok()?)
}

fn index(value: u32) -> Result<usize, EnvelopeError> {
    usize::try_from(value).map_err(|_| EnvelopeError::Size)
}

fn wire_size(byte_count: usize) -> Result<u32, EnvelopeError> {
    u32::try_from(byte_count).map_err(|_| EnvelopeError::Size)
}

fn add_size(left: u32, right: u32) -> Result<u32, EnvelopeError> {
    left.checked_add(right).ok_or(EnvelopeError::Size)
}

fn row_bytes(count: u32, width: u32) -> Result<u32, EnvelopeError> {
    count.checked_mul(width).ok_or(EnvelopeError::Size)
}

fn aligned_table_start(offset: u32) -> Result<u32, EnvelopeError> {
    offset
        .checked_next_multiple_of(TABLE_ALIGNMENT)
        .ok_or(EnvelopeError::Size)
}
