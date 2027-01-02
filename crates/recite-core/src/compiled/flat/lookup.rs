use std::cmp::Ordering;

use super::row_writer::RowWriter;

use super::scene_header::SCENE_HEADER_WIDTHS;
use super::strings::{BodyPool, STRING_REF_LEN, StringBudget, append_body_string};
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
pub(super) struct Lookup<'a>(LookupRows<'a>);

#[derive(Debug)]
pub(super) struct LookupRows<'a> {
    pool: BodyPool<'a>,
    table: Table<'a>,
}

impl<'a> Lookup<'a> {
    pub(super) fn read<'row>(
        envelope: &Envelope<'a>,
        table_index: usize,
        target_count: u32,
        remaining: &mut StringBudget,
        target_id: impl Fn(u32) -> Option<&'row str>,
    ) -> Result<Self, LookupError> {
        let mut budget = *remaining;
        let lookup = LookupRows::read(envelope, table_index, target_count, &mut budget)?
            .validate(target_id)?;
        *remaining = budget;
        Ok(lookup)
    }

    pub(super) fn len(&self) -> u32 {
        self.0.table.row_count
    }

    pub(super) fn entry(&self, row_index: u32) -> Result<(&'a str, u32), LookupError> {
        self.0.entry(row_index)
    }

    pub(super) fn find(&self, id: &str) -> Option<u32> {
        let mut start = 0;
        let mut end = self.0.table.row_count;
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

impl<'a> LookupRows<'a> {
    pub(super) fn read(
        envelope: &Envelope<'a>,
        table_index: usize,
        target_count: u32,
        remaining: &mut StringBudget,
    ) -> Result<Self, LookupError> {
        let table = envelope.table(table_index).ok_or(LookupError::Table)?;
        if table.row_width != LOOKUP_WIDTH {
            return Err(LookupError::Table);
        }
        if table.row_count != target_count {
            return Err(LookupError::RowCount);
        }

        let lookup = Self {
            pool: envelope.body_pool(),
            table,
        };
        // Budget the keys before comparisons so overlapping references cannot amplify scans.
        for ordinal in 0..target_count {
            let (id, _) = lookup.entry(ordinal)?;
            remaining.charge(id).ok_or(LookupError::String)?;
        }
        Ok(lookup)
    }

    pub(super) fn validate<'row>(
        self,
        target_id: impl Fn(u32) -> Option<&'row str>,
    ) -> Result<Lookup<'a>, LookupError> {
        let target_count = self.table.row_count;
        let mut previous = None;
        for row_index in 0..target_count {
            let (id, target) = self.entry(row_index)?;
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
        Ok(Lookup(self))
    }

    fn entry(&self, row_index: u32) -> Result<(&'a str, u32), LookupError> {
        let row = self.table.row(row_index).ok_or(LookupError::Table)?;
        let offset = word(row, 0).ok_or(LookupError::Table)?;
        let len = word(row, 4).ok_or(LookupError::Table)?;
        let target = word(row, STRING_REF_LEN).ok_or(LookupError::Table)?;
        let id = self.pool.get(offset, len).ok_or(LookupError::String)?;
        Ok((id, target))
    }
}

pub(super) fn validate_disjoint_ids(
    lines: &Lookup<'_>,
    choices: &Lookup<'_>,
) -> Result<(), LookupError> {
    let mut lines = (0..lines.0.table.row_count)
        .map(|i| lines.entry(i))
        .peekable();
    let mut choices = (0..choices.0.table.row_count)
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

#[cfg(test)]
pub(super) fn encode<'a>(
    entries: impl ExactSizeIterator<Item = (&'a str, u32)>,
    pool: &mut String,
    pool_offset: u32,
) -> Result<Vec<u8>, EnvelopeError> {
    super::row_writer::test_rows([lookup_byte_len(entries.len())?], |rows| {
        encode_into(entries, pool, pool_offset, &mut rows[0])
    })
    .map(|[rows]| rows)
}

pub(super) fn encode_into<'a>(
    mut entries: impl ExactSizeIterator<Item = (&'a str, u32)>,
    pool: &mut String,
    pool_offset: u32,
    rows: &mut RowWriter<'_>,
) -> Result<(), EnvelopeError> {
    let initial_len = pool.len();
    let result = entries.try_for_each(|(id, target)| {
        rows.extend_from_slice(&append_body_string(pool, pool_offset, id)?)?;
        rows.extend_from_slice(&target.to_le_bytes())?;
        Ok(())
    });
    if result.is_err() {
        pool.truncate(initial_len);
    }
    result?;
    Ok(())
}
