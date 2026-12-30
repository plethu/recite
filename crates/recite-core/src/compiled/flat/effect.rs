use std::ops::Range;

use crate::ast::EffectMode;
use crate::compiled::{CompiledEffect, EffectIndex, SourceMapIndex};
use crate::lexical::has_name_shape;

use super::argument::{self, ARGUMENT_WIDTH, ArgumentError, Arguments};
use super::metadata::METADATA_SCALARS_TABLE;
use super::source_files::SOURCE_MAP_TABLE;
use super::strings::{append_body_string, charge_string};
use super::{Envelope, EnvelopeError, Table, add_size, index, row_bytes, wire_size, word};

#[cfg(test)]
mod tests;

const EFFECT_TABLE: usize = METADATA_SCALARS_TABLE + 1;
const EFFECT_ARGUMENT_TABLE: usize = EFFECT_TABLE + 1;
pub(super) const EFFECT_ID_INDEX_TABLE: usize = EFFECT_ARGUMENT_TABLE + 1;
const EFFECT_WIDTH: u32 = 32;
const INDEX_WIDTH: u32 = 4;
const DEFERRED: u32 = 0;
const IMMEDIATE: u32 = 1;
const BLOCKING: u32 = 2;
pub(super) const EFFECT_WIDTHS: [u32; 3] = [EFFECT_WIDTH, ARGUMENT_WIDTH, INDEX_WIDTH];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum EffectError {
    Table,
    Id,
    Index,
    Function,
    Mode,
    SourceMap,
    ArgumentRange,
    StringBudget,
    Argument(ArgumentError),
    Envelope(EnvelopeError),
}

impl From<EnvelopeError> for EffectError {
    fn from(error: EnvelopeError) -> Self {
        Self::Envelope(error)
    }
}

#[derive(Debug)]
pub(super) struct Effects<'a, 'envelope> {
    envelope: &'envelope Envelope<'a>,
    rows: Table<'a>,
    args: Arguments<'a, 'envelope>,
}

#[derive(Debug)]
pub(super) struct EffectView<'a, 'envelope> {
    pub(super) id: &'a str,
    pub(super) mode: EffectMode,
    pub(super) function: &'a str,
    pub(super) args: Arguments<'a, 'envelope>,
    pub(super) source_map: SourceMapIndex,
}

struct EffectRow<'a> {
    id: &'a str,
    mode: EffectMode,
    function: &'a str,
    args: Range<u32>,
    source_map: SourceMapIndex,
}

impl<'a, 'envelope> Effects<'a, 'envelope> {
    pub(super) fn read(envelope: &'envelope Envelope<'a>) -> Result<Self, EffectError> {
        let rows = envelope.table(EFFECT_TABLE).ok_or(EffectError::Table)?;
        let args = envelope
            .table(EFFECT_ARGUMENT_TABLE)
            .ok_or(EffectError::Table)?;
        let sorted = envelope
            .table(EFFECT_ID_INDEX_TABLE)
            .ok_or(EffectError::Table)?;
        if [rows.row_width, args.row_width, sorted.row_width] != EFFECT_WIDTHS {
            return Err(EffectError::Table);
        }
        if sorted.row_count != rows.row_count {
            return Err(EffectError::Index);
        }
        let source_map_count = envelope
            .table(SOURCE_MAP_TABLE)
            .ok_or(EffectError::Table)?
            .row_count;
        let mut remaining = envelope.body_strings.len();
        let arg_count = args.row_count;
        let args =
            Arguments::read(envelope, &args, &mut remaining).map_err(EffectError::Argument)?;
        let effects = Self {
            envelope,
            rows,
            args,
        };

        let mut next = 0;
        for ordinal in 0..effects.len() {
            let row = effects.row(EffectIndex::new(ordinal))?;
            if row.args.start != next || row.args.end > arg_count {
                return Err(EffectError::ArgumentRange);
            }
            next = row.args.end;
            charge_string(row.id, &mut remaining).ok_or(EffectError::StringBudget)?;
            charge_string(row.function, &mut remaining).ok_or(EffectError::StringBudget)?;
            validate_fields(row.id, row.function, row.source_map, source_map_count)?;
        }
        if next != arg_count {
            return Err(EffectError::ArgumentRange);
        }
        effects.validate_index(&sorted)?;
        Ok(effects)
    }

    pub(super) fn len(&self) -> u32 {
        self.rows.row_count
    }

    pub(super) fn get(
        &self,
        effect: EffectIndex,
    ) -> Result<EffectView<'a, 'envelope>, EffectError> {
        let row = self.row(effect)?;
        Ok(EffectView {
            id: row.id,
            mode: row.mode,
            function: row.function,
            args: self
                .args
                .range(row.args)
                .ok_or(EffectError::ArgumentRange)?,
            source_map: row.source_map,
        })
    }

    fn row(&self, effect: EffectIndex) -> Result<EffectRow<'a>, EffectError> {
        let bytes = self.rows.row(effect.as_u32()).ok_or(EffectError::Table)?;
        let words: &[[u8; 4]; 8] = bytes
            .as_chunks::<4>()
            .0
            .try_into()
            .map_err(|_| EffectError::Table)?;
        let [
            id_offset,
            id_len,
            mode,
            function_offset,
            function_len,
            start,
            count,
            source_map,
        ] = words.map(u32::from_le_bytes);
        Ok(EffectRow {
            id: self
                .envelope
                .body_string(id_offset, id_len)
                .ok_or(EffectError::Id)?,
            mode: match mode {
                DEFERRED => EffectMode::Deferred,
                IMMEDIATE => EffectMode::Immediate,
                BLOCKING => EffectMode::Blocking,
                _ => return Err(EffectError::Mode),
            },
            function: self
                .envelope
                .body_string(function_offset, function_len)
                .ok_or(EffectError::Function)?,
            args: start..start.checked_add(count).ok_or(EffectError::ArgumentRange)?,
            source_map: SourceMapIndex::new(source_map),
        })
    }

    fn validate_index(&self, sorted: &Table<'_>) -> Result<(), EffectError> {
        // All ID lengths are budgeted. Strict order excludes repeated ordinals,
        // so equal counts prove coverage and each ID enters at most two comparisons.
        let mut previous = None;
        for ordinal in 0..sorted.row_count {
            let target = word(sorted.row(ordinal).ok_or(EffectError::Index)?, 0)
                .filter(|&target| target < self.len())
                .ok_or(EffectError::Index)?;
            let id = self.row(EffectIndex::new(target))?.id;
            if previous.is_some_and(|previous| previous >= id) {
                return Err(EffectError::Index);
            }
            previous = Some(id);
        }
        Ok(())
    }
}

fn validate_fields(
    id: &str,
    function: &str,
    source_map: SourceMapIndex,
    source_map_count: u32,
) -> Result<(), EffectError> {
    if id.trim().is_empty() {
        return Err(EffectError::Id);
    }
    if !has_name_shape(function) {
        return Err(EffectError::Function);
    }
    if source_map.as_u32() >= source_map_count {
        return Err(EffectError::SourceMap);
    }
    Ok(())
}

pub(super) fn table_byte_lengths(effects: &[CompiledEffect]) -> Result<[usize; 3], EnvelopeError> {
    let count = wire_size(effects.len())?;
    let args = effects.iter().try_fold(0, |total, effect| {
        add_size(total, wire_size(effect.args.len())?)
    })?;
    Ok([
        index(row_bytes(count, EFFECT_WIDTH)?)?,
        index(row_bytes(args, ARGUMENT_WIDTH)?)?,
        index(row_bytes(count, INDEX_WIDTH)?)?,
    ])
}

pub(super) fn encode(
    effects: &[CompiledEffect],
    source_map_count: u32,
    pool: &mut String,
    pool_offset: u32,
) -> Result<[Vec<u8>; 3], EffectError> {
    let mut tables = [Vec::new(), Vec::new(), Vec::new()];
    for (table, len) in tables.iter_mut().zip(table_byte_lengths(effects)?) {
        table
            .try_reserve_exact(len)
            .map_err(|_| EnvelopeError::Allocation)?;
    }
    let [rows, args, sorted] = &mut tables;
    let mut order = Vec::new();
    order
        .try_reserve_exact(effects.len())
        .map_err(|_| EnvelopeError::Allocation)?;
    order.extend(
        (0u32..)
            .zip(effects)
            .map(|(ordinal, effect)| (effect.id.as_str(), ordinal)),
    );
    order.sort_unstable_by_key(|&(id, _)| id);
    if order.windows(2).any(|pair| pair[0].0 == pair[1].0) {
        return Err(EffectError::Id);
    }
    for (_, ordinal) in order {
        sorted.extend_from_slice(&ordinal.to_le_bytes());
    }

    let initial_len = pool.len();
    let result = (|| {
        let mut start = 0;
        for effect in effects {
            let id = effect.id.as_str();
            validate_fields(id, &effect.function, effect.source_map, source_map_count)?;
            let count = wire_size(effect.args.len())?;
            let mode = match effect.mode {
                EffectMode::Deferred => DEFERRED,
                EffectMode::Immediate => IMMEDIATE,
                EffectMode::Blocking => BLOCKING,
            };
            rows.extend_from_slice(&append_body_string(pool, pool_offset, id)?);
            rows.extend_from_slice(&mode.to_le_bytes());
            rows.extend_from_slice(&append_body_string(pool, pool_offset, &effect.function)?);
            for word in [start, count, effect.source_map.as_u32()] {
                rows.extend_from_slice(&word.to_le_bytes());
            }
            start = add_size(start, count)?;
            for argument in &effect.args {
                args.extend_from_slice(
                    &argument::encode(argument, pool, pool_offset)
                        .map_err(EffectError::Argument)?,
                );
            }
        }
        Ok(())
    })();
    if result.is_err() {
        pool.truncate(initial_len);
    }
    result.map(|()| tables)
}
