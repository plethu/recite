use crate::AvailabilityReasonId;
use crate::compiled::{
    CompiledChoice, CompiledChoiceEcho, CompiledDivertTarget, CompiledLine, MetadataRange,
    SourceMapIndex,
};

use super::super::row_writer::RowWriter;

use super::super::condition::Root;
use super::super::strings::{STRING_REF_LEN, append_body_string};
use super::super::{EnvelopeError, add_size, index, row_bytes, wire_size};
use super::row::{
    ABSENT_INDEX, ECHO_EXPLICIT, ECHO_NONE, ECHO_SELECTED, HAS_REASON_OVERRIDE,
    HAS_REQUIREMENT_TEXT, TARGET_BLOCK, TARGET_END, TEXT_ROW_WIDTHS,
};
use super::{Result, TextRowError};

pub(in super::super) fn condition_roots(
    choices: &[CompiledChoice],
) -> impl Iterator<Item = Root<'_>> {
    choices.iter().filter_map(|choice| {
        choice
            .availability_requirement
            .as_ref()
            .map(Root::Expression)
    })
}

pub(in super::super) fn table_byte_lengths(
    lines: usize,
    choices: usize,
) -> std::result::Result<[usize; 2], EnvelopeError> {
    let [line_width, choice_width] = TEXT_ROW_WIDTHS;
    Ok([
        index(row_bytes(wire_size(lines)?, line_width)?)?,
        index(row_bytes(wire_size(choices)?, choice_width)?)?,
    ])
}

#[cfg(test)]
pub(in super::super) fn encode(
    lines: &[CompiledLine],
    choices: &[CompiledChoice],
    pool: &mut String,
    pool_offset: u32,
) -> Result<[Vec<u8>; 2]> {
    super::super::row_writer::test_rows(table_byte_lengths(lines.len(), choices.len())?, |rows| {
        encode_into(lines, choices, pool, pool_offset, rows)
    })
}

pub(in super::super) fn encode_into(
    lines: &[CompiledLine],
    choices: &[CompiledChoice],
    pool: &mut String,
    pool_offset: u32,
    tables: &mut [RowWriter<'_>; 2],
) -> Result<()> {
    let initial_len = pool.len();
    let result: Result<()> = (|| {
        let [line_table, choice_table] = tables;
        let mut writer = Writer { pool, pool_offset };
        for line in lines {
            writer.common(line_table, line.id.as_str(), line.metadata, line.source_map)?;
            let speaker = line.speaker.map(|speaker| speaker.as_u32());
            push_words(line_table, [encode_index(speaker)?])?;
        }
        let mut next_root = 0;
        for choice in choices {
            let root = if choice.availability_requirement.is_some() {
                let root = next_root;
                next_root = add_size(next_root, 1)?;
                Some(root)
            } else {
                None
            };
            writer.choice(choice_table, choice, encode_index(root)?)?;
        }
        Ok(())
    })();
    if result.is_err() {
        pool.truncate(initial_len);
    }
    result?;
    Ok(())
}

struct Writer<'a> {
    pool: &'a mut String,
    pool_offset: u32,
}

impl Writer<'_> {
    fn common(
        &mut self,
        table: &mut RowWriter<'_>,
        id: &str,
        metadata: MetadataRange,
        source_map: SourceMapIndex,
    ) -> Result<()> {
        self.string(table, Some(id))?;
        push_words(
            table,
            [metadata.start.as_u32(), metadata.len, source_map.as_u32()],
        )?;
        Ok(())
    }

    fn choice(
        &mut self,
        table: &mut RowWriter<'_>,
        choice: &CompiledChoice,
        root: u32,
    ) -> Result<()> {
        self.common(
            table,
            choice.id.as_str(),
            choice.metadata,
            choice.source_map,
        )?;
        let requirement_text = choice.availability_requirement_source_text.as_deref();
        let reason = choice
            .availability_reason_override
            .as_ref()
            .map(AvailabilityReasonId::as_str);
        let flags = (u32::from(requirement_text.is_some()) * HAS_REQUIREMENT_TEXT)
            | (u32::from(reason.is_some()) * HAS_REASON_OVERRIDE);
        push_words(table, [root, flags])?;
        self.string(table, requirement_text)?;
        self.string(table, reason)?;
        let target = match choice.target {
            CompiledDivertTarget::Block(block) => [TARGET_BLOCK, block.as_u32()],
            CompiledDivertTarget::End => [TARGET_END, 0],
        };
        push_words(table, target)?;
        let (echo, line_id) = match &choice.echo {
            CompiledChoiceEcho::None => (ECHO_NONE, None),
            CompiledChoiceEcho::SelectedText => (ECHO_SELECTED, None),
            CompiledChoiceEcho::ExplicitLine(id) => (ECHO_EXPLICIT, Some(id.as_str())),
        };
        push_words(table, [echo])?;
        self.string(table, line_id)
    }

    fn string(&mut self, table: &mut RowWriter<'_>, text: Option<&str>) -> Result<()> {
        let reference = match text {
            Some(text) => append_body_string(self.pool, self.pool_offset, text)?,
            None => [0; STRING_REF_LEN],
        };
        table.extend_from_slice(&reference)?;
        Ok(())
    }
}

fn encode_index(index: Option<u32>) -> Result<u32> {
    match index {
        Some(ABSENT_INDEX) => Err(TextRowError::Table),
        Some(index) => Ok(index),
        None => Ok(ABSENT_INDEX),
    }
}

fn push_words<const N: usize>(
    table: &mut RowWriter<'_>,
    words: [u32; N],
) -> std::result::Result<(), EnvelopeError> {
    for value in words {
        table.extend_from_slice(&value.to_le_bytes())?;
    }
    Ok(())
}
