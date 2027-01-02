use crate::compiled::CompiledDialogue;

use super::super::availability_reason::{self, REASON_TABLE};
use super::super::block_speaker::{self, BLOCK_TABLE, SPEAKER_TABLE};
use super::super::condition::{self, ARGUMENT_TABLE, ROOT_TABLE, Root};
use super::super::effect::{self, EFFECT_ID_INDEX_TABLE, EFFECT_TABLE};
use super::super::interpolation::{self, DESCRIPTOR_TABLE, ORDINAL_TABLE};
use super::super::lookup::{self, BLOCK_LOOKUP_TABLE, CHOICE_LOOKUP_TABLE, LINE_LOOKUP_TABLE};
use super::super::metadata::{self, METADATA_SCALARS_TABLE, METADATA_TABLE};
use super::super::scene_header::EncodedSceneHeader;
use super::super::source_files::{self, SOURCE_FILE_TABLE, SOURCE_MAP_TABLE};
use super::super::source_map;
use super::super::statements::{self, STATEMENT_TABLE};
use super::super::text_rows::{self, CHOICE_TABLE, LINE_TABLE};
use super::super::{EnvelopeError, body_pool_offset, wire_size, write};
use super::{Scene, SceneError, TABLE_COUNT, WIDTHS};

pub(in super::super) fn encode(dialogue: &CompiledDialogue) -> Result<Vec<u8>, SceneError> {
    let header = EncodedSceneHeader::encode(&dialogue.header, dialogue.default_block)
        .map_err(SceneError::Header)?;
    let mut roots = Vec::new();
    append_roots(&mut roots, text_rows::condition_roots(&dialogue.choices))?;
    let consumed = wire_size(roots.len())?;
    append_roots(
        &mut roots,
        statements::condition_roots(&dialogue.statements),
    )?;
    let lengths = table_lengths(dialogue, &header, &roots)?;
    let offset = body_pool_offset(&WIDTHS, &lengths)?;
    let mut pool = String::new();

    let blocks_lookup = lookup::encode(
        dialogue
            .block_lookup
            .as_slice()
            .iter()
            .map(|entry| (entry.id.as_str(), entry.index.as_u32())),
        &mut pool,
        offset,
    )?;
    let lines_lookup = lookup::encode(
        dialogue
            .line_lookup
            .as_slice()
            .iter()
            .map(|entry| (entry.id.as_str(), entry.index.as_u32())),
        &mut pool,
        offset,
    )?;
    let choices_lookup = lookup::encode(
        dialogue
            .choice_lookup
            .as_slice()
            .iter()
            .map(|entry| (entry.id.as_str(), entry.index.as_u32())),
        &mut pool,
        offset,
    )?;

    let sources =
        source_files::encode(&dialogue.sources, &mut pool, offset).map_err(SceneError::Sources)?;
    let spans = source_map::encode(&dialogue.source_maps, &dialogue.sources)
        .map_err(SceneError::SourceMap)?;
    let blocks = block_speaker::encode(&dialogue.blocks, &dialogue.speakers, &mut pool, offset)?;
    let metadata = metadata::encode(
        &dialogue.metadata,
        wire_size(dialogue.source_maps.len())?,
        &mut pool,
        offset,
    )
    .map_err(SceneError::Metadata)?;
    let effects = effect::encode(
        &dialogue.effects,
        wire_size(dialogue.source_maps.len())?,
        &mut pool,
        offset,
    )
    .map_err(SceneError::Effects)?;
    let condition_rows =
        condition::encode(&roots, &mut pool, offset).map_err(SceneError::Conditions)?;
    let reasons = availability_reason::encode(
        &dialogue.availability_reasons,
        &dialogue.condition_availability_reasons,
        &mut pool,
        offset,
    )
    .map_err(SceneError::Reasons)?;
    let interpolation =
        interpolation::encode(&dialogue.lines, &dialogue.choices, &mut pool, offset)
            .map_err(SceneError::Interpolation)?;
    let text = text_rows::encode(&dialogue.lines, &dialogue.choices, &mut pool, offset)
        .map_err(SceneError::Text)?;
    let statements = statements::encode(dialogue, consumed, &mut pool, offset)
        .map_err(SceneError::Statements)?;

    let mut tables: [&[u8]; TABLE_COUNT] = [&[]; TABLE_COUNT];
    tables[..BLOCK_LOOKUP_TABLE].copy_from_slice(&header.tables());
    tables[BLOCK_LOOKUP_TABLE..=CHOICE_LOOKUP_TABLE].copy_from_slice(&[
        &blocks_lookup,
        &lines_lookup,
        &choices_lookup,
    ]);
    tables[SOURCE_FILE_TABLE..SOURCE_MAP_TABLE]
        .copy_from_slice(&sources.each_ref().map(Vec::as_slice));
    tables[SOURCE_MAP_TABLE] = &spans;
    tables[BLOCK_TABLE..=SPEAKER_TABLE].copy_from_slice(&blocks.each_ref().map(Vec::as_slice));
    tables[METADATA_TABLE..=METADATA_SCALARS_TABLE]
        .copy_from_slice(&metadata.each_ref().map(Vec::as_slice));
    tables[EFFECT_TABLE..=EFFECT_ID_INDEX_TABLE]
        .copy_from_slice(&effects.each_ref().map(Vec::as_slice));
    tables[ROOT_TABLE..=ARGUMENT_TABLE]
        .copy_from_slice(&condition_rows.each_ref().map(Vec::as_slice));
    tables[REASON_TABLE..DESCRIPTOR_TABLE].copy_from_slice(&reasons.each_ref().map(Vec::as_slice));
    tables[DESCRIPTOR_TABLE..=ORDINAL_TABLE]
        .copy_from_slice(&interpolation.each_ref().map(Vec::as_slice));
    tables[LINE_TABLE..=CHOICE_TABLE].copy_from_slice(&text.each_ref().map(Vec::as_slice));
    tables[STATEMENT_TABLE..].copy_from_slice(&statements.each_ref().map(Vec::as_slice));
    if tables.map(<[u8]>::len) != lengths {
        return Err(EnvelopeError::Table.into());
    }
    let bytes = write(&WIDTHS, &tables, &pool, &header.header_strings)?;
    Scene::read(&bytes)?;
    Ok(bytes)
}

fn append_roots<'a>(
    roots: &mut Vec<Root<'a>>,
    pending: impl Iterator<Item = Root<'a>>,
) -> Result<(), EnvelopeError> {
    for root in pending {
        roots
            .try_reserve(1)
            .map_err(|_| EnvelopeError::Allocation)?;
        roots.push(root);
    }
    Ok(())
}

fn table_lengths(
    dialogue: &CompiledDialogue,
    header: &EncodedSceneHeader<'_>,
    roots: &[Root<'_>],
) -> Result<[usize; TABLE_COUNT], SceneError> {
    let mut lengths = [0; TABLE_COUNT];
    lengths[..BLOCK_LOOKUP_TABLE].copy_from_slice(&header.tables().map(<[u8]>::len));
    lengths[BLOCK_LOOKUP_TABLE] = lookup::lookup_byte_len(dialogue.block_lookup.len())?;
    lengths[LINE_LOOKUP_TABLE] = lookup::lookup_byte_len(dialogue.line_lookup.len())?;
    lengths[CHOICE_LOOKUP_TABLE] = lookup::lookup_byte_len(dialogue.choice_lookup.len())?;
    lengths[SOURCE_FILE_TABLE..SOURCE_MAP_TABLE]
        .copy_from_slice(&source_files::table_byte_lengths(&dialogue.sources)?);
    lengths[SOURCE_MAP_TABLE] = source_map::table_byte_len(dialogue.source_maps.len())?;
    lengths[BLOCK_TABLE..=SPEAKER_TABLE].copy_from_slice(&block_speaker::table_byte_lengths(
        dialogue.blocks.len(),
        dialogue.speakers.len(),
    )?);
    lengths[METADATA_TABLE..=METADATA_SCALARS_TABLE]
        .copy_from_slice(&metadata::table_byte_lengths(&dialogue.metadata)?);
    lengths[EFFECT_TABLE..=EFFECT_ID_INDEX_TABLE]
        .copy_from_slice(&effect::table_byte_lengths(&dialogue.effects)?);
    lengths[ROOT_TABLE..=ARGUMENT_TABLE]
        .copy_from_slice(&condition::table_byte_lengths(roots).map_err(SceneError::Conditions)?);
    lengths[REASON_TABLE..DESCRIPTOR_TABLE].copy_from_slice(
        &availability_reason::table_byte_lengths(
            &dialogue.availability_reasons,
            &dialogue.condition_availability_reasons,
        )?,
    );
    lengths[DESCRIPTOR_TABLE..=ORDINAL_TABLE].copy_from_slice(
        &interpolation::table_byte_lengths(&dialogue.lines, &dialogue.choices)
            .map_err(SceneError::Interpolation)?,
    );
    lengths[LINE_TABLE..=CHOICE_TABLE].copy_from_slice(&text_rows::table_byte_lengths(
        dialogue.lines.len(),
        dialogue.choices.len(),
    )?);
    lengths[STATEMENT_TABLE..].copy_from_slice(
        &statements::table_byte_lengths(dialogue.statements.len(), dialogue.match_arms.len())
            .map_err(SceneError::Statements)?,
    );
    Ok(lengths)
}
