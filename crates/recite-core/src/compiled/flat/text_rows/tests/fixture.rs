use crate::compiled::{CompiledChoice, CompiledDialogue};

use super::super::super::tests::fixture::call;
use super::super::super::{
    availability_reason as reasons, body_pool_offset, condition, interpolation, lookup, metadata,
    source_files, source_map, write,
};
use super::super::{
    self as text_rows, CHOICE_TABLE, LINE_TABLE, ReferencedCounts, TEXT_ROW_WIDTHS,
};

pub(super) const COUNTS: ReferencedCounts = ReferencedCounts {
    blocks: 1,
    speakers: 1,
    metadata: 1,
    source_maps: 2,
};

const SOURCE_TABLE: usize = lookup::CHOICE_LOOKUP_TABLE + 1;
const ROOT_TABLE: usize = condition::ARGUMENT_TABLE + 1 - condition::CONDITION_WIDTHS.len();
const REASON_TABLE: usize =
    reasons::MAPPING_LOOKUP_TABLE + 1 - reasons::AVAILABILITY_REASON_WIDTHS.len();
const DESCRIPTOR_TABLE: usize = reasons::MAPPING_LOOKUP_TABLE + 1;
pub(super) const WIDTHS: [u32; CHOICE_TABLE + 1] = {
    let mut widths = [4; CHOICE_TABLE + 1];
    widths[lookup::LINE_LOOKUP_TABLE] = lookup::LOOKUP_WIDTH;
    widths[lookup::CHOICE_LOOKUP_TABLE] = lookup::LOOKUP_WIDTH;
    widths[source_files::SOURCE_MAP_TABLE] = source_map::SOURCE_MAP_WIDTH;
    put(&mut widths, SOURCE_TABLE, source_files::SOURCE_FILE_WIDTHS);
    put(
        &mut widths,
        metadata::METADATA_TABLE,
        metadata::METADATA_WIDTHS,
    );
    put(&mut widths, ROOT_TABLE, condition::CONDITION_WIDTHS);
    put(
        &mut widths,
        REASON_TABLE,
        reasons::AVAILABILITY_REASON_WIDTHS,
    );
    put(
        &mut widths,
        DESCRIPTOR_TABLE,
        interpolation::INTERPOLATION_WIDTHS,
    );
    put(&mut widths, LINE_TABLE, TEXT_ROW_WIDTHS);
    widths
};

const fn put<const N: usize>(target: &mut [u32], start: usize, values: [u32; N]) {
    let mut i = 0;
    while i < N {
        target[start + i] = values[i];
        i += 1;
    }
}

pub(super) fn encode(dialogue: &CompiledDialogue) -> (Vec<u8>, usize) {
    let trailing = call("statement");
    let roots: Vec<_> = text_rows::condition_roots(&dialogue.choices)
        .chain([condition::Root::DirectCall(&trailing)])
        .collect();
    pack(dialogue, &roots)
}

pub(super) fn pack(dialogue: &CompiledDialogue, roots: &[condition::Root<'_>]) -> (Vec<u8>, usize) {
    pack_with_interpolation_choices(dialogue, roots, &dialogue.choices)
}

pub(super) fn pack_with_interpolation_choices(
    dialogue: &CompiledDialogue,
    roots: &[condition::Root<'_>],
    interpolation_choices: &[CompiledChoice],
) -> (Vec<u8>, usize) {
    let mut lengths = [0; WIDTHS.len()];
    lengths[lookup::LINE_LOOKUP_TABLE] =
        lookup::lookup_byte_len(dialogue.line_lookup.len()).unwrap();
    lengths[lookup::CHOICE_LOOKUP_TABLE] =
        lookup::lookup_byte_len(dialogue.choice_lookup.len()).unwrap();
    lengths[SOURCE_TABLE..source_files::SOURCE_MAP_TABLE]
        .copy_from_slice(&source_files::table_byte_lengths(&dialogue.sources).unwrap());
    lengths[source_files::SOURCE_MAP_TABLE] =
        source_map::table_byte_len(dialogue.source_maps.len()).unwrap();
    lengths[metadata::METADATA_TABLE..=metadata::METADATA_SCALARS_TABLE]
        .copy_from_slice(&metadata::table_byte_lengths(&dialogue.metadata).unwrap());
    lengths[ROOT_TABLE..REASON_TABLE]
        .copy_from_slice(&condition::table_byte_lengths(roots).unwrap());
    lengths[REASON_TABLE..DESCRIPTOR_TABLE].copy_from_slice(
        &reasons::table_byte_lengths(
            &dialogue.availability_reasons,
            &dialogue.condition_availability_reasons,
        )
        .unwrap(),
    );
    lengths[DESCRIPTOR_TABLE..LINE_TABLE].copy_from_slice(
        &interpolation::table_byte_lengths(&dialogue.lines, interpolation_choices).unwrap(),
    );
    lengths[LINE_TABLE..].copy_from_slice(
        &text_rows::table_byte_lengths(dialogue.lines.len(), dialogue.choices.len()).unwrap(),
    );
    let offset = body_pool_offset(&WIDTHS, &lengths).unwrap();
    let mut pool = String::new();
    let sources = source_files::encode(&dialogue.sources, &mut pool, offset).unwrap();
    let spans = source_map::encode(&dialogue.source_maps, &dialogue.sources).unwrap();
    let metadata =
        metadata::encode(&dialogue.metadata, COUNTS.source_maps, &mut pool, offset).unwrap();
    let conditions = condition::encode(roots, &mut pool, offset).unwrap();
    let reasons = reasons::encode(
        &dialogue.availability_reasons,
        &dialogue.condition_availability_reasons,
        &mut pool,
        offset,
    )
    .unwrap();

    let prefix_len = pool.len();
    let texts =
        interpolation::encode(&dialogue.lines, interpolation_choices, &mut pool, offset).unwrap();
    let rows = text_rows::encode(&dialogue.lines, &dialogue.choices, &mut pool, offset).unwrap();
    let entries = dialogue
        .line_lookup
        .as_slice()
        .iter()
        .map(|entry| (entry.id.as_str(), entry.index.as_u32()));
    let lines = lookup::encode(entries, &mut pool, offset).unwrap();
    let entries = dialogue
        .choice_lookup
        .as_slice()
        .iter()
        .map(|entry| (entry.id.as_str(), entry.index.as_u32()));
    let choices = lookup::encode(entries, &mut pool, offset).unwrap();

    let mut tables: [&[u8]; WIDTHS.len()] = [&[]; WIDTHS.len()];
    tables[lookup::LINE_LOOKUP_TABLE] = &lines;
    tables[lookup::CHOICE_LOOKUP_TABLE] = &choices;
    tables[SOURCE_TABLE..source_files::SOURCE_MAP_TABLE]
        .copy_from_slice(&sources.each_ref().map(Vec::as_slice));
    tables[source_files::SOURCE_MAP_TABLE] = &spans;
    tables[metadata::METADATA_TABLE..=metadata::METADATA_SCALARS_TABLE]
        .copy_from_slice(&metadata.each_ref().map(Vec::as_slice));
    tables[ROOT_TABLE..REASON_TABLE].copy_from_slice(&conditions.each_ref().map(Vec::as_slice));
    tables[REASON_TABLE..DESCRIPTOR_TABLE].copy_from_slice(&reasons.each_ref().map(Vec::as_slice));
    tables[DESCRIPTOR_TABLE..LINE_TABLE].copy_from_slice(&texts.each_ref().map(Vec::as_slice));
    tables[LINE_TABLE..].copy_from_slice(&rows.each_ref().map(Vec::as_slice));
    assert_eq!(tables.map(<[u8]>::len), lengths);
    (
        write(&WIDTHS, &tables, &pool, "header").unwrap(),
        pool.len() - prefix_len,
    )
}
