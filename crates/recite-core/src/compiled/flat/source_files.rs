use crate::compiled::{BLAKE3_DIGEST_LEN, CompiledSourceFile, SourceFileIndex};

use super::row_writer::RowWriter;

use super::lookup::CHOICE_LOOKUP_TABLE;
use super::strings::{BodyPool, StringBudget, append_body_string};
use super::{
    Envelope, EnvelopeError, Table, add_size, file_range, index, row_bytes, wire_size, word,
};

#[cfg(test)]
mod tests;

pub(super) const SOURCE_FILE_TABLE: usize = CHOICE_LOOKUP_TABLE + 1;
const SOURCE_DIGEST_TABLE: usize = SOURCE_FILE_TABLE + 1;
const SOURCE_INDEX_TABLE: usize = SOURCE_DIGEST_TABLE + 1;
pub(super) const SOURCE_MAP_TABLE: usize = SOURCE_INDEX_TABLE + 1;

const FILE_WIDTH: u32 = 24;
const DIGEST_WIDTH: u32 = 1;
const INDEX_WIDTH: u32 = 4;
pub(super) const SOURCE_FILE_WIDTHS: [u32; 3] = [FILE_WIDTH, DIGEST_WIDTH, INDEX_WIDTH];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum SourceFilesError {
    Table,
    Range,
    Path,
    Fingerprint,
    StringBudget,
    Index,
    Envelope(EnvelopeError),
}

impl From<EnvelopeError> for SourceFilesError {
    fn from(error: EnvelopeError) -> Self {
        Self::Envelope(error)
    }
}

#[derive(Debug, Eq, PartialEq)]
pub struct SourceFileView<'a> {
    pub path: &'a str,
    pub algorithm: &'a str,
    pub digest: &'a [u8],
}

impl<'a> From<&'a CompiledSourceFile> for SourceFileView<'a> {
    fn from(source: &'a CompiledSourceFile) -> Self {
        Self {
            path: &source.path,
            algorithm: source.fingerprint.algorithm().as_str(),
            digest: source.fingerprint.digest().as_bytes(),
        }
    }
}

#[derive(Debug)]
pub(super) struct SourceFiles<'a> {
    pool: BodyPool<'a>,
    files: Table<'a>,
    digests: &'a [u8],
}

impl<'a> SourceFiles<'a> {
    pub(super) fn read(
        envelope: &Envelope<'a>,
        remaining: &mut StringBudget,
    ) -> Result<Self, SourceFilesError> {
        let files = envelope
            .table(SOURCE_FILE_TABLE)
            .ok_or(SourceFilesError::Table)?;
        let digests = envelope
            .table(SOURCE_DIGEST_TABLE)
            .ok_or(SourceFilesError::Table)?;
        let sorted = envelope
            .table(SOURCE_INDEX_TABLE)
            .ok_or(SourceFilesError::Table)?;
        if [files.row_width, digests.row_width, sorted.row_width] != SOURCE_FILE_WIDTHS {
            return Err(SourceFilesError::Table);
        }
        if sorted.row_count != files.row_count {
            return Err(SourceFilesError::Index);
        }

        let sources = Self {
            pool: envelope.body_pool(),
            files,
            digests: digests.rows,
        };
        let mut budget = *remaining;
        sources.validate_ranges(&mut budget)?;
        // Strict order rules out repeated rows. The equal counts then prove coverage,
        // and each disjoint path participates in at most two adjacent comparisons.
        let mut previous = None;
        for ordinal in 0..sorted.row_count {
            let target = word(sorted.row(ordinal).ok_or(SourceFilesError::Index)?, 0)
                .ok_or(SourceFilesError::Index)?;
            let path = sources
                .path(SourceFileIndex::new(target))
                .ok_or(SourceFilesError::Index)?;
            if previous.is_some_and(|previous| previous >= path) {
                return Err(SourceFilesError::Path);
            }
            previous = Some(path);
        }
        *remaining = budget;
        Ok(sources)
    }

    pub(super) fn len(&self) -> u32 {
        self.files.row_count
    }

    pub(super) fn get(&self, source: SourceFileIndex) -> Option<SourceFileView<'a>> {
        self.row(source)?.view(self.pool, self.digests)
    }

    pub(super) fn path(&self, source: SourceFileIndex) -> Option<&'a str> {
        let row = self
            .files
            .fixed_row::<{ FILE_WIDTH as usize }>(source.as_u32())?;
        let [offset, len] = row.first_chunk::<8>()?.as_chunks::<4>().0 else {
            return None;
        };
        self.pool
            .get(u32::from_le_bytes(*offset), u32::from_le_bytes(*len))
    }

    fn row(&self, source: SourceFileIndex) -> Option<FileRow> {
        let words: &[[u8; 4]; 6] = self
            .files
            .row(source.as_u32())?
            .as_chunks::<4>()
            .0
            .try_into()
            .ok()?;
        let [
            path_offset,
            path_len,
            algorithm_offset,
            algorithm_len,
            digest_offset,
            digest_len,
        ] = words.map(u32::from_le_bytes);
        Some(FileRow {
            path_offset,
            path_len,
            algorithm_offset,
            algorithm_len,
            digest_offset,
            digest_len,
        })
    }

    fn validate_ranges(&self, remaining: &mut StringBudget) -> Result<(), SourceFilesError> {
        // Source strings occupy one contiguous run within the shared body pool.
        // Prove each row's ranges disjoint before inspecting strings for content.
        let mut string_cursor = None;
        let mut digest_cursor = 0;
        for ordinal in 0..self.len() {
            let row = self
                .row(SourceFileIndex::new(ordinal))
                .ok_or(SourceFilesError::Table)?;
            if string_cursor.is_some_and(|cursor| cursor != row.path_offset)
                || row.path_offset.checked_add(row.path_len) != Some(row.algorithm_offset)
                || row.digest_offset != digest_cursor
            {
                return Err(SourceFilesError::Range);
            }
            string_cursor = Some(add_size(row.algorithm_offset, row.algorithm_len)?);
            digest_cursor = add_size(row.digest_offset, row.digest_len)?;

            let file = row
                .view(self.pool, self.digests)
                .ok_or(SourceFilesError::Range)?;
            remaining
                .charge(file.path)
                .ok_or(SourceFilesError::StringBudget)?;
            remaining
                .charge(file.algorithm)
                .ok_or(SourceFilesError::StringBudget)?;
            if file.path.is_empty() {
                return Err(SourceFilesError::Path);
            }
            if file.algorithm.trim().is_empty()
                || file.digest.is_empty()
                || (file.algorithm == "blake3" && file.digest.len() != BLAKE3_DIGEST_LEN)
            {
                return Err(SourceFilesError::Fingerprint);
            }
        }
        if index(digest_cursor)? != self.digests.len() {
            return Err(SourceFilesError::Range);
        }
        Ok(())
    }
}

struct FileRow {
    path_offset: u32,
    path_len: u32,
    algorithm_offset: u32,
    algorithm_len: u32,
    digest_offset: u32,
    digest_len: u32,
}

impl FileRow {
    fn view<'a>(&self, pool: BodyPool<'a>, digests: &'a [u8]) -> Option<SourceFileView<'a>> {
        let digest_end = self.digest_offset.checked_add(self.digest_len)?;
        Some(SourceFileView {
            path: pool.get(self.path_offset, self.path_len)?,
            algorithm: pool.get(self.algorithm_offset, self.algorithm_len)?,
            digest: file_range(digests, self.digest_offset, digest_end)?,
        })
    }
}

pub(super) fn table_byte_lengths(
    sources: &[CompiledSourceFile],
) -> Result<[usize; 3], EnvelopeError> {
    let count = wire_size(sources.len())?;
    let digests = sources
        .iter()
        .map(|source| source.fingerprint.digest().as_bytes().len());
    table_lengths(count, digests)
}

fn table_lengths(
    count: u32,
    mut digest_lengths: impl Iterator<Item = usize>,
) -> Result<[usize; 3], EnvelopeError> {
    let files = index(row_bytes(count, FILE_WIDTH)?)?;
    let sorted = index(row_bytes(count, INDEX_WIDTH)?)?;
    let digest_bytes = digest_lengths.try_fold(0, |total, len| add_size(total, wire_size(len)?))?;
    Ok([files, index(digest_bytes)?, sorted])
}

#[cfg(test)]
pub(super) fn encode(
    sources: &[CompiledSourceFile],
    pool: &mut String,
    pool_offset: u32,
) -> Result<[Vec<u8>; 3], SourceFilesError> {
    super::row_writer::test_rows(table_byte_lengths(sources)?, |rows| {
        encode_into(sources, pool, pool_offset, rows)
    })
}

pub(super) fn encode_into(
    sources: &[CompiledSourceFile],
    pool: &mut String,
    pool_offset: u32,
    tables: &mut [RowWriter<'_>; 3],
) -> Result<(), SourceFilesError> {
    let mut order = Vec::new();
    order
        .try_reserve_exact(sources.len())
        .map_err(|_| EnvelopeError::Allocation)?;
    for (ordinal, source) in (0..).zip(sources) {
        if source.path.is_empty() {
            return Err(SourceFilesError::Path);
        }
        order.push((source.path.as_str(), ordinal));
    }
    order.sort_unstable_by_key(|&(path, _)| path);
    if order.windows(2).any(|pair| pair[0].0 == pair[1].0) {
        return Err(SourceFilesError::Path);
    }

    let [files, digests, sorted] = tables;
    for (_, ordinal) in order {
        sorted.extend_from_slice(&u32::to_le_bytes(ordinal))?;
    }

    let initial_len = pool.len();
    for source in sources {
        if let Err(error) = append_file(files, digests, source, pool, pool_offset) {
            pool.truncate(initial_len);
            return Err(error.into());
        }
    }
    Ok(())
}

fn append_file(
    files: &mut RowWriter<'_>,
    digests: &mut RowWriter<'_>,
    source: &CompiledSourceFile,
    pool: &mut String,
    pool_offset: u32,
) -> Result<(), EnvelopeError> {
    let algorithm = source.fingerprint.algorithm().as_str();
    let digest = source.fingerprint.digest().as_bytes();
    files.extend_from_slice(&append_body_string(pool, pool_offset, &source.path)?)?;
    files.extend_from_slice(&append_body_string(pool, pool_offset, algorithm)?)?;
    files.extend_from_slice(&wire_size(digests.len())?.to_le_bytes())?;
    files.extend_from_slice(&wire_size(digest.len())?.to_le_bytes())?;
    digests.extend_from_slice(digest)?;
    Ok(())
}
