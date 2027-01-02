use crate::compiled::{
    BlockIndex, CompiledDivertTarget, MetadataIndex, MetadataRange, SourceMapIndex, SpeakerIndex,
};

use super::super::interpolation::{InterpolationRows, InterpolationView, ORDINAL_TABLE, RowCounts};
use super::super::strings::BodyPool;
use super::super::strings::StringBudget;
use super::super::{Envelope, Table, add_size, word};
use super::{Result, TextRowError};

pub(in super::super) const LINE_TABLE: usize = ORDINAL_TABLE + 1;
pub(in super::super) const CHOICE_TABLE: usize = LINE_TABLE + 1;
pub(in super::super) const TEXT_ROW_WIDTHS: [u32; 2] = [24, 64];

pub(super) const ABSENT_INDEX: u32 = u32::MAX;
pub(super) const HAS_REQUIREMENT_TEXT: u32 = 1;
pub(super) const HAS_REASON_OVERRIDE: u32 = 2;
pub(super) const TARGET_END: u32 = 0;
pub(super) const TARGET_BLOCK: u32 = 1;
pub(super) const ECHO_NONE: u32 = 0;
pub(super) const ECHO_SELECTED: u32 = 1;
pub(super) const ECHO_EXPLICIT: u32 = 2;

#[derive(Debug)]
pub(in super::super) struct LineView<'a> {
    pub(in super::super) id: &'a str,
    pub(in super::super) interpolation: InterpolationView<'a>,
    pub(in super::super) speaker: Option<SpeakerIndex>,
    pub(in super::super) metadata: MetadataRange,
    pub(in super::super) source_map: SourceMapIndex,
}

#[derive(Debug)]
pub(in super::super) struct ChoiceView<'a> {
    pub(in super::super) id: &'a str,
    pub(in super::super) interpolation: InterpolationView<'a>,
    pub(in super::super) metadata: MetadataRange,
    pub(in super::super) availability_requirement: Option<u32>,
    pub(in super::super) availability_requirement_source_text: Option<&'a str>,
    pub(in super::super) availability_reason_override: Option<&'a str>,
    pub(in super::super) target: CompiledDivertTarget,
    pub(in super::super) echo: EchoView<'a>,
    pub(in super::super) source_map: SourceMapIndex,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum EchoView<'a> {
    None,
    SelectedText,
    ExplicitLine(&'a str),
}

#[derive(Debug)]
pub(super) struct Rows<'a> {
    pool: BodyPool<'a>,
    lines: Table<'a>,
    choices: Table<'a>,
    interpolation: InterpolationRows<'a>,
}

impl<'a> Rows<'a> {
    pub(super) fn read(envelope: &Envelope<'a>, remaining: &mut StringBudget) -> Result<Self> {
        let lines = envelope.table(LINE_TABLE).ok_or(TextRowError::Table)?;
        let choices = envelope.table(CHOICE_TABLE).ok_or(TextRowError::Table)?;
        if [lines.row_width, choices.row_width] != TEXT_ROW_WIDTHS {
            return Err(TextRowError::Table);
        }
        let counts = RowCounts {
            lines: lines.row_count,
            choices: choices.row_count,
        };
        let interpolation = InterpolationRows::read(envelope, counts, remaining)
            .map_err(TextRowError::Interpolation)?;
        Ok(Self {
            pool: envelope.body_pool(),
            lines,
            choices,
            interpolation,
        })
    }

    pub(super) fn counts(&self) -> RowCounts {
        RowCounts {
            lines: self.lines.row_count,
            choices: self.choices.row_count,
        }
    }

    pub(super) fn line_id(&self, ordinal: u32) -> Option<&'a str> {
        self.string(self.lines.row(ordinal)?, 0).ok()
    }

    pub(super) fn choice_id(&self, ordinal: u32) -> Option<&'a str> {
        self.string(self.choices.row(ordinal)?, 0).ok()
    }

    #[inline]
    pub(super) fn line<const VALIDATE: bool>(&self, ordinal: u32) -> Result<LineView<'a>> {
        let row = self
            .lines
            .fixed_row::<{ TEXT_ROW_WIDTHS[0] as usize }>(ordinal)
            .ok_or(TextRowError::Table)?;
        let [offset, len, start, count, source_map, speaker] = words(row)?;
        Ok(LineView {
            id: if VALIDATE {
                self.pool.get(offset, len).ok_or(TextRowError::String)?
            } else {
                self.pool.validated(offset, len)
            },
            interpolation: self.interpolation.get(ordinal).ok_or(TextRowError::Table)?,
            speaker: optional_index(speaker).map(SpeakerIndex::new),
            metadata: MetadataRange::new(MetadataIndex::new(start), count),
            source_map: SourceMapIndex::new(source_map),
        })
    }

    #[inline(always)]
    pub(super) fn choice<const VALIDATE: bool>(&self, ordinal: u32) -> Result<ChoiceView<'a>> {
        let row = self
            .choices
            .fixed_row::<{ TEXT_ROW_WIDTHS[1] as usize }>(ordinal)
            .ok_or(TextRowError::Table)?;
        let [
            id_offset,
            id_len,
            start,
            count,
            source_map,
            requirement,
            flags,
            requirement_offset,
            requirement_len,
            reason_offset,
            reason_len,
            target,
            block,
            echo,
            echo_offset,
            echo_len,
        ] = words(row)?;
        let interpolation = add_size(self.lines.row_count, ordinal)?;
        if VALIDATE && flags & !(HAS_REQUIREMENT_TEXT | HAS_REASON_OVERRIDE) != 0 {
            return Err(TextRowError::Flags);
        }
        let text = |offset, len| {
            if VALIDATE {
                self.pool.get(offset, len).ok_or(TextRowError::String)
            } else {
                Ok(self.pool.validated(offset, len))
            }
        };
        let optional_text = |offset, len, flag| {
            if flags & flag != 0 {
                Ok(Some(text(offset, len)?))
            } else if !VALIDATE || (offset | len) == 0 {
                Ok(None)
            } else {
                Err(TextRowError::Flags)
            }
        };
        let target = match target {
            TARGET_END if !VALIDATE || block == 0 => CompiledDivertTarget::End,
            TARGET_BLOCK => CompiledDivertTarget::Block(BlockIndex::new(block)),
            _ => return Err(TextRowError::Target),
        };
        let echo = match echo {
            ECHO_NONE if !VALIDATE || (echo_offset | echo_len) == 0 => EchoView::None,
            ECHO_SELECTED if !VALIDATE || (echo_offset | echo_len) == 0 => EchoView::SelectedText,
            ECHO_EXPLICIT => EchoView::ExplicitLine(text(echo_offset, echo_len)?),
            _ => return Err(TextRowError::Echo),
        };
        Ok(ChoiceView {
            id: text(id_offset, id_len)?,
            interpolation: self
                .interpolation
                .get(interpolation)
                .ok_or(TextRowError::Table)?,
            metadata: MetadataRange::new(MetadataIndex::new(start), count),
            availability_requirement: optional_index(requirement),
            availability_requirement_source_text: optional_text(
                requirement_offset,
                requirement_len,
                HAS_REQUIREMENT_TEXT,
            )?,
            availability_reason_override: optional_text(
                reason_offset,
                reason_len,
                HAS_REASON_OVERRIDE,
            )?,
            target,
            echo,
            source_map: SourceMapIndex::new(source_map),
        })
    }

    fn string(&self, row: &[u8], position: usize) -> Result<&'a str> {
        self.pool
            .get(field(row, position)?, field(row, position + 4)?)
            .ok_or(TextRowError::String)
    }
}

fn optional_index(value: u32) -> Option<u32> {
    (value != ABSENT_INDEX).then_some(value)
}

fn field(row: &[u8], position: usize) -> Result<u32> {
    word(row, position).ok_or(TextRowError::Table)
}

#[inline]
fn words<const N: usize>(row: &[u8]) -> Result<[u32; N]> {
    let words: &[[u8; 4]; N] = row
        .as_chunks::<4>()
        .0
        .try_into()
        .map_err(|_| TextRowError::Table)?;
    Ok(words.map(u32::from_le_bytes))
}
