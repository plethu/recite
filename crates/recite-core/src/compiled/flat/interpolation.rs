use std::ops::Range;

use crate::ast::InterpolationType;
use crate::compiled::CompiledInterpolationMode;

use super::availability_reason::MAPPING_LOOKUP_TABLE;
use super::{Envelope, EnvelopeError, add_size, index, wire_size, word};

mod encode;
mod validate;

#[cfg(test)]
mod tests;

pub(super) use encode::{encode, table_byte_lengths};

const DESCRIPTOR_TABLE: usize = MAPPING_LOOKUP_TABLE + 1;
pub(super) const ORDINAL_TABLE: usize = DESCRIPTOR_TABLE + INTERPOLATION_WIDTHS.len() - 1;
const DESCRIPTOR_WIDTH: u32 = 44;
const BINDING_WIDTH: u32 = 28;
const ORDINAL_WIDTH: u32 = 4;
const DESCRIPTOR_LEN: usize = DESCRIPTOR_WIDTH as usize;
const BINDING_LEN: usize = BINDING_WIDTH as usize;
const ORDINAL_LEN: usize = ORDINAL_WIDTH as usize;
pub(super) const INTERPOLATION_WIDTHS: [u32; 3] = [DESCRIPTOR_WIDTH, BINDING_WIDTH, ORDINAL_WIDTH];

const LEGACY: u32 = 1;
const HAS_PLURAL: u32 = 2;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum InterpolationError {
    Table,
    Partition,
    Flags,
    String,
    StringBudget,
    Text,
    Binding,
    Order,
    Witness,
    Plural,
    Envelope(EnvelopeError),
}

impl From<EnvelopeError> for InterpolationError {
    fn from(error: EnvelopeError) -> Self {
        Self::Envelope(error)
    }
}

type Result<T> = std::result::Result<T, InterpolationError>;

#[derive(Clone, Copy)]
pub(super) struct RowCounts {
    pub(super) lines: u32,
    pub(super) choices: u32,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct TextPair<'a> {
    pub(super) decoded: &'a str,
    pub(super) authored: &'a str,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct BindingView<'a> {
    pub(super) name: &'a str,
    pub(super) value: &'a str,
    pub(super) value_type: InterpolationType,
}

#[derive(Debug)]
pub(super) struct InterpolationView<'a> {
    pub(super) mode: CompiledInterpolationMode,
    pub(super) singular: TextPair<'a>,
    pub(super) plural: Option<TextPair<'a>>,
    pub(super) bindings: Bindings<'a>,
}

#[derive(Debug)]
pub(super) struct InterpolationRows<'a> {
    pool: Pool<'a>,
    descriptors: &'a [[u8; DESCRIPTOR_LEN]],
    bindings: &'a [[u8; BINDING_LEN]],
    ordinals: &'a [[u8; ORDINAL_LEN]],
}

#[derive(Clone, Copy, Debug)]
struct Pool<'a> {
    offset: u32,
    text: &'a str,
}

impl<'a> Pool<'a> {
    fn read(self, row: &[u8], position: usize) -> Result<&'a str> {
        let offset = required_word(row, position)?;
        let len = required_word(row, position + 4)?;
        let start = offset
            .checked_sub(self.offset)
            .ok_or(InterpolationError::String)?;
        let end = add_size(offset, len)? - self.offset;
        self.text
            .get(index(start)?..index(end)?)
            .ok_or(InterpolationError::String)
    }
}

#[derive(Debug)]
pub(super) struct Bindings<'a> {
    pool: Pool<'a>,
    rows: &'a [[u8; BINDING_LEN]],
}

impl<'a> Bindings<'a> {
    pub(super) fn iter(&self) -> impl ExactSizeIterator<Item = Result<BindingView<'a>>> + '_ {
        self.rows.iter().map(|row| self.decode(row))
    }

    fn decode(&self, row: &[u8; BINDING_LEN]) -> Result<BindingView<'a>> {
        Ok(BindingView {
            name: self.pool.read(row, 0)?,
            value: self.pool.read(row, 8)?,
            value_type: match required_word(row, 16)? {
                0 => InterpolationType::String,
                1 => InterpolationType::Integer,
                2 => InterpolationType::Float,
                3 => InterpolationType::Boolean,
                _ => return Err(InterpolationError::Binding),
            },
        })
    }
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
enum Witness {
    Singular(u32),
    Plural(u32),
    Unused,
}

impl Witness {
    fn read(row: &[u8; BINDING_LEN]) -> Result<Self> {
        let offset = required_word(row, 24)?;
        match required_word(row, 20)? {
            0 if offset == 0 => Ok(Self::Unused),
            1 => Ok(Self::Singular(offset)),
            2 => Ok(Self::Plural(offset)),
            _ => Err(InterpolationError::Witness),
        }
    }
}

impl<'a> InterpolationRows<'a> {
    pub(super) fn read(
        envelope: &Envelope<'a>,
        counts: RowCounts,
        remaining: &mut usize,
    ) -> Result<Self> {
        let tables = [0, 1, 2].map(|i| envelope.table(DESCRIPTOR_TABLE + i));
        let [Some(descriptors), Some(bindings), Some(ordinals)] = tables else {
            return Err(InterpolationError::Table);
        };
        if [
            descriptors.row_width,
            bindings.row_width,
            ordinals.row_width,
        ] != INTERPOLATION_WIDTHS
        {
            return Err(InterpolationError::Table);
        }
        let rows = Self::from_tables(
            Pool {
                offset: envelope.pool_offset,
                text: envelope.body_strings,
            },
            [descriptors.rows, bindings.rows, ordinals.rows],
        )?;
        rows.validate(counts, remaining)?;
        Ok(rows)
    }

    pub(super) fn get(&self, ordinal: u32) -> Option<InterpolationView<'a>> {
        self.descriptor(index(ordinal).ok()?)
            .ok()
            .map(|(view, _)| view)
    }

    fn from_tables(
        pool: Pool<'a>,
        [descriptors, bindings, ordinals]: [&'a [u8]; 3],
    ) -> Result<Self> {
        let (descriptors, descriptor_tail) = descriptors.as_chunks();
        let (bindings, binding_tail) = bindings.as_chunks();
        let (ordinals, ordinal_tail) = ordinals.as_chunks();
        if !descriptor_tail.is_empty() || !binding_tail.is_empty() || !ordinal_tail.is_empty() {
            return Err(InterpolationError::Table);
        }
        Ok(Self {
            pool,
            descriptors,
            bindings,
            ordinals,
        })
    }

    fn descriptor(&self, ordinal: usize) -> Result<(InterpolationView<'a>, Range<usize>)> {
        let row = self
            .descriptors
            .get(ordinal)
            .ok_or(InterpolationError::Table)?;
        let flags = required_word(row, 0)?;
        let mode = match flags {
            0 | HAS_PLURAL => CompiledInterpolationMode::Current,
            LEGACY => CompiledInterpolationMode::Legacy,
            _ => return Err(InterpolationError::Flags),
        };
        let decoded = self.pool.read(row, 4)?;
        let authored = if mode == CompiledInterpolationMode::Legacy {
            require_zero(&row[12..20])?;
            decoded
        } else {
            self.pool.read(row, 12)?
        };
        let plural = if flags & HAS_PLURAL != 0 {
            Some(TextPair {
                decoded: self.pool.read(row, 20)?,
                authored: self.pool.read(row, 28)?,
            })
        } else {
            require_zero(&row[20..36])?;
            None
        };
        let start = required_word(row, 36)?;
        let count = required_word(row, 40)?;
        let range = index(start)?..index(add_size(start, count)?)?;
        let bindings = self
            .bindings
            .get(range.clone())
            .ok_or(InterpolationError::Partition)?;
        Ok((
            InterpolationView {
                mode,
                singular: TextPair { decoded, authored },
                plural,
                bindings: Bindings {
                    pool: self.pool,
                    rows: bindings,
                },
            },
            range,
        ))
    }
}

fn required_word(row: &[u8], offset: usize) -> Result<u32> {
    word(row, offset).ok_or(InterpolationError::Table)
}

fn require_zero(bytes: &[u8]) -> Result<()> {
    if bytes.iter().any(|&byte| byte != 0) {
        return Err(InterpolationError::Flags);
    }
    Ok(())
}
