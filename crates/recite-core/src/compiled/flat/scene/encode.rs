use super::super::row_writer::RowWriter;
use crate::compiled::{CompiledAssetHeader, CompiledDialogue, SchemaFingerprint};

use super::super::availability_reason::{self, REASON_TABLE};
use super::super::block_speaker::{self, BLOCK_TABLE};
use super::super::condition::{self, ROOT_TABLE, Root};
use super::super::effect::{self, EFFECT_TABLE};
use super::super::interpolation::{self, DESCRIPTOR_TABLE};
use super::super::lookup::{self, BLOCK_LOOKUP_TABLE, CHOICE_LOOKUP_TABLE, LINE_LOOKUP_TABLE};
use super::super::metadata::{self, METADATA_TABLE};
use super::super::scene_header::{EncodedSceneHeader, SCENE_HEADER_WIDTHS};
use super::super::schema::{TABLE_COUNT, WIDTHS, place};
use super::super::source_files::{self, SOURCE_FILE_TABLE, SOURCE_MAP_TABLE};
use super::super::source_map;
use super::super::statements::{self, STATEMENT_TABLE};
use super::super::text_rows::{self, LINE_TABLE};
use super::super::{Envelope, EnvelopeError, TABLE_ALIGNMENT, plan_output, wire_size, write};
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
    let choice_roots = text_rows::condition_roots(&dialogue.choices).count();
    let statement_roots = statements::condition_roots(&dialogue.statements).count();
    let root_count = choice_roots
        .checked_add(statement_roots)
        .ok_or(EnvelopeError::Size)?;
    wire_size(root_count)?;
    let consumed = wire_size(choice_roots)?;
    let mut roots = Vec::new();
    roots
        .try_reserve_exact(root_count)
        .map_err(|_| EnvelopeError::Allocation)?;
    roots.extend(text_rows::condition_roots(&dialogue.choices));
    roots.extend(statements::condition_roots(&dialogue.statements));
    let lengths = table_lengths(dialogue, &header, &roots)?;
    let body_len = super::body_size::body_byte_len(dialogue, &roots)?;
    let mut output = plan_output(
        &WIDTHS,
        lengths.into_iter(),
        body_len,
        header.header_strings.len(),
    )?;
    let offset = output.pool_offset;
    let mut pool = String::new();
    pool.try_reserve_exact(body_len)
        .map_err(|_| EnvelopeError::Allocation)?;
    let mut tables = output.rows::<TABLE_COUNT>()?;
    for (table, header_bytes) in tables.iter_mut().zip(header.tables()) {
        table.extend_from_slice(header_bytes)?;
    }

    lookup::encode_into(
        dialogue
            .block_lookup
            .as_slice()
            .iter()
            .map(|entry| (entry.id.as_str(), entry.index.as_u32())),
        &mut pool,
        offset,
        &mut tables[BLOCK_LOOKUP_TABLE],
    )?;
    lookup::encode_into(
        dialogue
            .line_lookup
            .as_slice()
            .iter()
            .map(|entry| (entry.id.as_str(), entry.index.as_u32())),
        &mut pool,
        offset,
        &mut tables[LINE_LOOKUP_TABLE],
    )?;
    lookup::encode_into(
        dialogue
            .choice_lookup
            .as_slice()
            .iter()
            .map(|entry| (entry.id.as_str(), entry.index.as_u32())),
        &mut pool,
        offset,
        &mut tables[CHOICE_LOOKUP_TABLE],
    )?;

    source_files::encode_into(
        &dialogue.sources,
        &mut pool,
        offset,
        group(&mut tables, SOURCE_FILE_TABLE)?,
    )
    .map_err(SceneError::Sources)?;
    source_map::encode_into(
        &dialogue.source_maps,
        &dialogue.sources,
        &mut tables[SOURCE_MAP_TABLE],
    )
    .map_err(SceneError::SourceMap)?;
    block_speaker::encode_into(
        &dialogue.blocks,
        &dialogue.speakers,
        &mut pool,
        offset,
        group(&mut tables, BLOCK_TABLE)?,
    )?;
    let source_map_count = wire_size(dialogue.source_maps.len())?;
    metadata::encode_into(
        &dialogue.metadata,
        source_map_count,
        &mut pool,
        offset,
        group(&mut tables, METADATA_TABLE)?,
    )
    .map_err(SceneError::Metadata)?;
    effect::encode_into(
        &dialogue.effects,
        source_map_count,
        &mut pool,
        offset,
        group(&mut tables, EFFECT_TABLE)?,
    )
    .map_err(SceneError::Effects)?;
    condition::encode_into(&roots, &mut pool, offset, group(&mut tables, ROOT_TABLE)?)
        .map_err(SceneError::Conditions)?;
    availability_reason::encode_into(
        &dialogue.availability_reasons,
        &dialogue.condition_availability_reasons,
        &mut pool,
        offset,
        group(&mut tables, REASON_TABLE)?,
    )
    .map_err(SceneError::Reasons)?;
    interpolation::encode_into(
        &dialogue.lines,
        &dialogue.choices,
        &mut pool,
        offset,
        group(&mut tables, DESCRIPTOR_TABLE)?,
    )
    .map_err(SceneError::Interpolation)?;
    text_rows::encode_into(
        &dialogue.lines,
        &dialogue.choices,
        &mut pool,
        offset,
        group(&mut tables, LINE_TABLE)?,
    )
    .map_err(SceneError::Text)?;
    statements::encode_into(
        dialogue,
        consumed,
        &mut pool,
        offset,
        group(&mut tables, STATEMENT_TABLE)?,
    )
    .map_err(SceneError::Statements)?;

    if tables.iter().any(|row| !row.is_complete()) || pool.len() != body_len {
        return Err(EnvelopeError::Table.into());
    }
    let bytes = output.finish(&pool, &header.header_strings);
    let envelope = Envelope::read(&bytes, &WIDTHS)?;
    let scene = Scene::read_checked_tables(&envelope)?;
    let minimum_len = scene.required_file_len(0)?;
    Ok((fund_expansion(bytes, minimum_len)?, minimum_len))
}

fn group<'rows, 'bytes, const N: usize>(
    rows: &'rows mut [RowWriter<'bytes>; TABLE_COUNT],
    start: usize,
) -> Result<&'rows mut [RowWriter<'bytes>; N], EnvelopeError> {
    rows[start..].first_chunk_mut().ok_or(EnvelopeError::Table)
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
