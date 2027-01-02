use crate::compiled::{CompiledAssetHeader, CompiledDialogue, SchemaFingerprint};

use super::super::availability_reason::{self, REASON_TABLE};
use super::super::block_speaker::{self, BLOCK_TABLE};
use super::super::condition::{self, ROOT_TABLE, Root};
use super::super::effect::{self, EFFECT_TABLE};
use super::super::interpolation::{self, DESCRIPTOR_TABLE};
use super::super::lookup::{self, BLOCK_LOOKUP_TABLE, CHOICE_LOOKUP_TABLE, LINE_LOOKUP_TABLE};
use super::super::metadata::{self, METADATA_TABLE};
use super::super::scene_header::{EncodedSceneHeader, SCENE_HEADER_WIDTHS};
use super::super::schema::{TABLE_COUNT, WIDTHS, place, place_rows};
use super::super::source_files::{self, SOURCE_FILE_TABLE, SOURCE_MAP_TABLE};
use super::super::source_map;
use super::super::statements::{self, STATEMENT_TABLE};
use super::super::text_rows::{self, LINE_TABLE};
use super::super::{Envelope, EnvelopeError, TABLE_ALIGNMENT, body_pool_offset, wire_size, write};
use super::{Scene, SceneError};

pub(in super::super) fn encode(dialogue: &CompiledDialogue) -> Result<Vec<u8>, SceneError> {
    let (bytes, _) = encode_first(dialogue, &dialogue.header)?;
    Ok(bytes)
}

pub(in super::super) fn encode_under(
    dialogue: &CompiledDialogue,
    headers: &[CompiledAssetHeader],
) -> Result<Vec<Vec<u8>>, SceneError> {
    let mut order = Vec::new();
    let mut output = Vec::new();
    order
        .try_reserve_exact(headers.len())
        .map_err(|_| EnvelopeError::Allocation)?;
    output
        .try_reserve_exact(headers.len())
        .map_err(|_| EnvelopeError::Allocation)?;
    order.extend(0..headers.len());
    output.resize_with(headers.len(), Vec::new);
    // The next table is aligned, so digest lengths in the same alignment
    // interval place the body at identical offsets.
    let digest_span = |index: usize| match &headers[index].schema_fingerprint {
        SchemaFingerprint::NoSchema => 0,
        SchemaFingerprint::Fingerprint(value) => value
            .digest()
            .as_bytes()
            .len()
            .div_ceil(TABLE_ALIGNMENT as usize),
    };
    order.sort_unstable_by_key(|&index| digest_span(index));
    for group in order.chunk_by(|&left, &right| digest_span(left) == digest_span(right)) {
        let Some((&first, others)) = group.split_first() else {
            continue;
        };
        let (bytes, minimum_len) = encode_first(dialogue, &headers[first])?;
        if !others.is_empty() {
            let (envelope, _) = Envelope::read_prefix(&bytes, &WIDTHS)?;
            let mut tables = [&[][..]; TABLE_COUNT];
            for (index, table) in tables
                .iter_mut()
                .enumerate()
                .skip(SCENE_HEADER_WIDTHS.len())
            {
                *table = envelope.table(index).ok_or(EnvelopeError::Table)?.rows;
            }
            for &index in others {
                let header = EncodedSceneHeader::encode(&headers[index], dialogue.default_block)
                    .map_err(SceneError::Header)?;
                let mut tables = tables;
                place(&mut tables, 0, header.tables());
                let bytes = write(
                    &WIDTHS,
                    &tables,
                    envelope.body_strings,
                    &header.header_strings,
                )?;
                output[index] = fund_expansion(bytes, minimum_len)?;
            }
        }
        output[first] = bytes;
    }
    Ok(output)
}

fn encode_first(
    dialogue: &CompiledDialogue,
    header: &CompiledAssetHeader,
) -> Result<(Vec<u8>, usize), SceneError> {
    let header =
        EncodedSceneHeader::encode(header, dialogue.default_block).map_err(SceneError::Header)?;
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
    place(&mut tables, 0, header.tables());
    place(
        &mut tables,
        BLOCK_LOOKUP_TABLE,
        [&blocks_lookup, &lines_lookup, &choices_lookup],
    );
    place_rows(&mut tables, SOURCE_FILE_TABLE, &sources);
    tables[SOURCE_MAP_TABLE] = &spans;
    place_rows(&mut tables, BLOCK_TABLE, &blocks);
    place_rows(&mut tables, METADATA_TABLE, &metadata);
    place_rows(&mut tables, EFFECT_TABLE, &effects);
    place_rows(&mut tables, ROOT_TABLE, &condition_rows);
    place_rows(&mut tables, REASON_TABLE, &reasons);
    place_rows(&mut tables, DESCRIPTOR_TABLE, &interpolation);
    place_rows(&mut tables, LINE_TABLE, &text);
    place_rows(&mut tables, STATEMENT_TABLE, &statements);
    if tables.map(<[u8]>::len) != lengths {
        return Err(EnvelopeError::Table.into());
    }
    let bytes = write(&WIDTHS, &tables, &pool, &header.header_strings)?;
    let envelope = Envelope::read(&bytes, &WIDTHS)?;
    let scene = Scene::read_checked_tables(&envelope)?;
    let minimum_len = scene.required_file_len(0)?;
    Ok((fund_expansion(bytes, minimum_len)?, minimum_len))
}

fn fund_expansion(mut bytes: Vec<u8>, minimum_len: usize) -> Result<Vec<u8>, SceneError> {
    if minimum_len > bytes.len() {
        bytes
            .try_reserve_exact(minimum_len - bytes.len())
            .map_err(|_| EnvelopeError::Allocation)?;
        bytes.resize(minimum_len, 0);
    }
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
    place(&mut lengths, 0, header.tables().map(<[u8]>::len));
    lengths[BLOCK_LOOKUP_TABLE] = lookup::lookup_byte_len(dialogue.block_lookup.len())?;
    lengths[LINE_LOOKUP_TABLE] = lookup::lookup_byte_len(dialogue.line_lookup.len())?;
    lengths[CHOICE_LOOKUP_TABLE] = lookup::lookup_byte_len(dialogue.choice_lookup.len())?;
    place(
        &mut lengths,
        SOURCE_FILE_TABLE,
        source_files::table_byte_lengths(&dialogue.sources)?,
    );
    lengths[SOURCE_MAP_TABLE] = source_map::table_byte_len(dialogue.source_maps.len())?;
    place(
        &mut lengths,
        BLOCK_TABLE,
        block_speaker::table_byte_lengths(dialogue.blocks.len(), dialogue.speakers.len())?,
    );
    place(
        &mut lengths,
        METADATA_TABLE,
        metadata::table_byte_lengths(&dialogue.metadata)?,
    );
    place(
        &mut lengths,
        EFFECT_TABLE,
        effect::table_byte_lengths(&dialogue.effects)?,
    );
    place(
        &mut lengths,
        ROOT_TABLE,
        condition::table_byte_lengths(roots).map_err(SceneError::Conditions)?,
    );
    place(
        &mut lengths,
        REASON_TABLE,
        availability_reason::table_byte_lengths(
            &dialogue.availability_reasons,
            &dialogue.condition_availability_reasons,
        )?,
    );
    place(
        &mut lengths,
        DESCRIPTOR_TABLE,
        interpolation::table_byte_lengths(&dialogue.lines, &dialogue.choices)
            .map_err(SceneError::Interpolation)?,
    );
    place(
        &mut lengths,
        LINE_TABLE,
        text_rows::table_byte_lengths(dialogue.lines.len(), dialogue.choices.len())?,
    );
    place(
        &mut lengths,
        STATEMENT_TABLE,
        statements::table_byte_lengths(dialogue.statements.len(), dialogue.match_arms.len())
            .map_err(SceneError::Statements)?,
    );
    Ok(lengths)
}
