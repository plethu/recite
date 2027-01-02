use crate::compiled::{
    CompiledAvailabilityReason, CompiledBlock, CompiledChoice, CompiledConditionAvailabilityReason,
    CompiledDialogue, CompiledEffect, CompiledLine, CompiledMetadataEntry, CompiledSourceFile,
    CompiledSourceMapEntry, CompiledSpeaker,
};

use super::super::{
    EnvelopeError, availability_reason, block_speaker, condition, effect, interpolation, lookup,
    metadata, row_writer::RowWriter, source_files, source_map, statements, text_rows,
};

pub(in crate::compiled::flat) fn encode_block_speaker(
    blocks: &[CompiledBlock],
    speakers: &[CompiledSpeaker],
    pool: &mut String,
    pool_offset: u32,
) -> Result<[Vec<u8>; 2], EnvelopeError> {
    test_rows(
        block_speaker::table_byte_lengths(blocks.len(), speakers.len())?,
        |rows| block_speaker::encode_into(blocks, speakers, pool, pool_offset, rows),
    )
}

pub(in crate::compiled::flat) fn encode_effect(
    effects: &[CompiledEffect],
    source_map_count: u32,
    pool: &mut String,
    pool_offset: u32,
) -> Result<[Vec<u8>; 3], effect::EffectError> {
    test_rows(effect::table_byte_lengths(effects)?, |rows| {
        effect::encode_into(effects, source_map_count, pool, pool_offset, rows)
    })
}

pub(in crate::compiled::flat) fn encode_metadata(
    entries: &[CompiledMetadataEntry],
    source_map_count: u32,
    pool: &mut String,
    pool_offset: u32,
) -> Result<[Vec<u8>; 2], metadata::MetadataError> {
    test_rows(metadata::table_byte_lengths(entries)?, |rows| {
        metadata::encode_into(entries, source_map_count, pool, pool_offset, rows)
    })
}

pub(in crate::compiled::flat) fn encode_source_files(
    sources: &[CompiledSourceFile],
    pool: &mut String,
    pool_offset: u32,
) -> Result<[Vec<u8>; 3], source_files::SourceFilesError> {
    test_rows(source_files::table_byte_lengths(sources)?, |rows| {
        source_files::encode_into(sources, pool, pool_offset, rows)
    })
}

pub(in crate::compiled::flat) fn encode_source_map(
    entries: &[CompiledSourceMapEntry],
    sources: &[CompiledSourceFile],
) -> Result<Vec<u8>, source_map::SourceMapError> {
    test_rows([source_map::table_byte_len(entries.len())?], |rows| {
        source_map::encode_into(entries, sources, &mut rows[0])
    })
    .map(|[rows]| rows)
}

pub(in crate::compiled::flat) fn encode_condition(
    roots: &[condition::Root<'_>],
    pool: &mut String,
    pool_offset: u32,
) -> Result<[Vec<u8>; 4], condition::ConditionError> {
    test_rows(condition::table_byte_lengths(roots)?, |rows| {
        condition::encode_into(roots, pool, pool_offset, rows)
    })
}

pub(in crate::compiled::flat) fn encode_interpolation(
    lines: &[CompiledLine],
    choices: &[CompiledChoice],
    pool: &mut String,
    pool_offset: u32,
) -> Result<[Vec<u8>; 3], interpolation::InterpolationError> {
    test_rows(interpolation::table_byte_lengths(lines, choices)?, |rows| {
        interpolation::encode_into(lines, choices, pool, pool_offset, rows)
    })
}

pub(in crate::compiled::flat) fn encode_statements(
    dialogue: &CompiledDialogue,
    consumed_roots: u32,
    pool: &mut String,
    pool_offset: u32,
) -> Result<[Vec<u8>; 2], statements::StatementError> {
    test_rows(
        statements::table_byte_lengths(dialogue.statements.len(), dialogue.match_arms.len())?,
        |rows| statements::encode_into(dialogue, consumed_roots, pool, pool_offset, rows),
    )
}

pub(in crate::compiled::flat) fn encode_text_rows(
    lines: &[CompiledLine],
    choices: &[CompiledChoice],
    pool: &mut String,
    pool_offset: u32,
) -> Result<[Vec<u8>; 2], text_rows::TextRowError> {
    test_rows(
        text_rows::table_byte_lengths(lines.len(), choices.len())?,
        |rows| text_rows::encode_into(lines, choices, pool, pool_offset, rows),
    )
}

pub(in crate::compiled::flat) fn encode_availability_reason(
    reasons: &[CompiledAvailabilityReason],
    mappings: &[CompiledConditionAvailabilityReason],
    pool: &mut String,
    pool_offset: u32,
) -> Result<[Vec<u8>; 5], availability_reason::AvailabilityReasonError> {
    test_rows(
        availability_reason::table_byte_lengths(reasons, mappings)?,
        |rows| availability_reason::encode_into(reasons, mappings, pool, pool_offset, rows),
    )
}

pub(in crate::compiled::flat) fn encode_lookup<'a>(
    entries: impl ExactSizeIterator<Item = (&'a str, u32)>,
    pool: &mut String,
    pool_offset: u32,
) -> Result<Vec<u8>, EnvelopeError> {
    test_rows([lookup::lookup_byte_len(entries.len())?], |rows| {
        lookup::encode_into(entries, pool, pool_offset, &mut rows[0])
    })
    .map(|[rows]| rows)
}

pub(in crate::compiled::flat) fn test_rows<const N: usize, E: From<EnvelopeError>>(
    lengths: [usize; N],
    encode: impl FnOnce(&mut [RowWriter<'_>; N]) -> Result<(), E>,
) -> Result<[Vec<u8>; N], E> {
    let mut rows = lengths.map(|len| vec![0; len]);
    let mut writers = rows.each_mut().map(|row| RowWriter::new(row));
    encode(&mut writers)?;
    if writers.iter().any(|row| !row.is_complete()) {
        return Err(EnvelopeError::Table.into());
    }
    Ok(rows)
}
