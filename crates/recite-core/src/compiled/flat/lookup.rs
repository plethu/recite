use std::cmp::Ordering;

use super::scene_header::SCENE_HEADER_WIDTHS;
use super::strings::{STRING_REF_LEN, append_body_string};
use super::{Envelope, EnvelopeError, Table, index, row_bytes, wire_size, word};

#[cfg(test)]
mod tests;

pub(super) const BLOCK_LOOKUP_TABLE: usize = SCENE_HEADER_WIDTHS.len();
pub(super) const LINE_LOOKUP_TABLE: usize = BLOCK_LOOKUP_TABLE + 1;
pub(super) const CHOICE_LOOKUP_TABLE: usize = LINE_LOOKUP_TABLE + 1;
pub(super) const LOOKUP_WIDTH: u32 = 12;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum LookupError {
    Table,
    RowCount,
    String,
    Order,
    TargetIndex,
    TargetId,
    LineChoiceClash,
}

#[derive(Debug)]
pub(super) struct Lookup<'a, 'envelope> {
    envelope: &'envelope Envelope<'a>,
    table: Table<'a>,
}

impl<'a, 'envelope> Lookup<'a, 'envelope> {
    pub(super) fn read<'row>(
        envelope: &'envelope Envelope<'a>,
        ordinal: usize,
        target_count: u32,
        target_id: impl Fn(u32) -> Option<&'row str>,
    ) -> Result<Self, LookupError> {
        let table = envelope.table(ordinal).ok_or(LookupError::Table)?;
        if table.row_width != LOOKUP_WIDTH {
            return Err(LookupError::Table);
        }
        if table.row_count != target_count {
            return Err(LookupError::RowCount);
        }

        let lookup = Self { envelope, table };
        // Overlapping prefixes could make comparisons quadratic in the file size.
        // The writer stores each lookup ID once in this table's part of the pool.
        let mut remaining = envelope.body_strings.len();
        let mut previous = None;
        for row_index in 0..target_count {
            let (id, target) = lookup.entry(row_index)?;
            remaining = remaining.checked_sub(id.len()).ok_or(LookupError::String)?;
            if previous.is_some_and(|previous| previous >= id) {
                return Err(LookupError::Order);
            }
            if target >= target_count {
                return Err(LookupError::TargetIndex);
            }
            if target_id(target) != Some(id) {
                return Err(LookupError::TargetId);
            }
            previous = Some(id);
        }
        Ok(lookup)
    }

    pub(super) fn entry(&self, row_index: u32) -> Result<(&'a str, u32), LookupError> {
        let row = self.table.row(row_index).ok_or(LookupError::Table)?;
        let offset = word(row, 0).ok_or(LookupError::Table)?;
        let len = word(row, 4).ok_or(LookupError::Table)?;
        let target = word(row, STRING_REF_LEN).ok_or(LookupError::Table)?;
        let id = self
            .envelope
            .body_string(offset, len)
            .ok_or(LookupError::String)?;
        Ok((id, target))
    }

    pub(super) fn find(&self, id: &str) -> Option<u32> {
        let mut start = 0;
        let mut end = self.table.row_count;
        while start < end {
            let middle = start.midpoint(end);
            let (candidate, target) = self.entry(middle).ok()?;
            match candidate.cmp(id) {
                Ordering::Less => start = middle + 1,
                Ordering::Greater => end = middle,
                Ordering::Equal => return Some(target),
            }
        }
        None
    }
}

pub(super) fn validate_disjoint_ids(
    lines: &Lookup<'_, '_>,
    choices: &Lookup<'_, '_>,
) -> Result<(), LookupError> {
    let mut lines = (0..lines.table.row_count)
        .map(|i| lines.entry(i))
        .peekable();
    let mut choices = (0..choices.table.row_count)
        .map(|i| choices.entry(i))
        .peekable();

    while let (Some(&line), Some(&choice)) = (lines.peek(), choices.peek()) {
        match line?.0.cmp(choice?.0) {
            Ordering::Less => {
                lines.next();
            }
            Ordering::Greater => {
                choices.next();
            }
            Ordering::Equal => return Err(LookupError::LineChoiceClash),
        }
    }
    Ok(())
}

pub(super) fn lookup_byte_len(count: usize) -> Result<usize, EnvelopeError> {
    index(row_bytes(wire_size(count)?, LOOKUP_WIDTH)?)
}

pub(super) fn encode<'a>(
    mut entries: impl ExactSizeIterator<Item = (&'a str, u32)>,
    pool: &mut String,
    pool_offset: u32,
) -> Result<Vec<u8>, EnvelopeError> {
    let mut rows = Vec::new();
    rows.try_reserve_exact(lookup_byte_len(entries.len())?)
        .map_err(|_| EnvelopeError::Allocation)?;

    let initial_len = pool.len();
    let result = entries.try_for_each(|(id, target)| {
        rows.extend_from_slice(&append_body_string(pool, pool_offset, id)?);
        rows.extend_from_slice(&target.to_le_bytes());
        Ok(())
    });
    if result.is_err() {
        pool.truncate(initial_len);
    }
    result?;
    Ok(rows)
}
