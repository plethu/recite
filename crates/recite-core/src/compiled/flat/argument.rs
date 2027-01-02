use std::ops::Range;

use crate::compiled::CompiledArgument;
use crate::lexical::has_name_shape;

use super::scalar::{self, SCALAR_LEN, SCALAR_WIDTH, ScalarError, ScalarView};
use super::strings::{BodyPool, append_body_string, charge_string};
use super::{Envelope, EnvelopeError, Table, index, word};

#[cfg(test)]
mod tests;

pub(super) const ARGUMENT_WIDTH: u32 = SCALAR_WIDTH;
const IDENTIFIER: u32 = 4;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum ArgumentError {
    Table,
    Identifier,
    StringBudget,
    Scalar(ScalarError),
    Envelope(EnvelopeError),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum ArgumentView<'a> {
    Identifier(&'a str),
    Value(ScalarView<'a>),
}

#[derive(Debug)]
pub(super) struct Arguments<'a> {
    pool: BodyPool<'a>,
    rows: &'a [[u8; SCALAR_LEN]],
}

impl<'a> Arguments<'a> {
    pub(super) fn read(
        envelope: &Envelope<'a>,
        table: &Table<'a>,
        remaining: &mut usize,
    ) -> Result<Self, ArgumentError> {
        if table.row_width != ARGUMENT_WIDTH {
            return Err(ArgumentError::Table);
        }
        let (rows, _) = table.rows.as_chunks::<SCALAR_LEN>();
        let args = Self {
            pool: envelope.body_pool(),
            rows,
        };
        for argument in args.iter() {
            match argument? {
                ArgumentView::Identifier(name) => {
                    charge_string(name, remaining).ok_or(ArgumentError::StringBudget)?;
                    if !has_name_shape(name) {
                        return Err(ArgumentError::Identifier);
                    }
                }
                ArgumentView::Value(ScalarView::String(value)) => {
                    charge_string(value, remaining).ok_or(ArgumentError::StringBudget)?;
                }
                ArgumentView::Value(_) => {}
            }
        }
        Ok(args)
    }

    pub(super) fn range(&self, range: Range<u32>) -> Option<Self> {
        Some(Self {
            pool: self.pool,
            rows: self
                .rows
                .get(index(range.start).ok()?..index(range.end).ok()?)?,
        })
    }

    pub(super) fn iter(
        &self,
    ) -> impl ExactSizeIterator<Item = Result<ArgumentView<'a>, ArgumentError>> + Clone + use<'a>
    {
        let pool = self.pool;
        self.rows.iter().map(move |row| read(pool, row))
    }
}

fn read<'a>(pool: BodyPool<'a>, row: &[u8; SCALAR_LEN]) -> Result<ArgumentView<'a>, ArgumentError> {
    if word(row, 0) == Some(IDENTIFIER) {
        let offset = word(row, 4).ok_or(ArgumentError::Identifier)?;
        let len = word(row, 8).ok_or(ArgumentError::Identifier)?;
        return pool
            .get(offset, len)
            .map(ArgumentView::Identifier)
            .ok_or(ArgumentError::Identifier);
    }
    scalar::read(pool, row)
        .map(ArgumentView::Value)
        .map_err(ArgumentError::Scalar)
}

pub(super) fn encode(
    argument: &CompiledArgument,
    pool: &mut String,
    pool_offset: u32,
) -> Result<[u8; SCALAR_LEN], ArgumentError> {
    match argument {
        CompiledArgument::Identifier(name) => {
            if !has_name_shape(name) {
                return Err(ArgumentError::Identifier);
            }
            let mut row = [0; SCALAR_LEN];
            let (tag, payload) = row.split_at_mut(4);
            tag.copy_from_slice(&IDENTIFIER.to_le_bytes());
            payload.copy_from_slice(
                &append_body_string(pool, pool_offset, name).map_err(ArgumentError::Envelope)?,
            );
            Ok(row)
        }
        CompiledArgument::Value(value) => {
            scalar::encode(value, pool, pool_offset).map_err(ArgumentError::Scalar)
        }
    }
}
