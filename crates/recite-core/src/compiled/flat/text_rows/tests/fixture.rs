use super::super::super::schema::place;
use crate::compiled::flat::tests::encode::encode_availability_reason;
use crate::compiled::flat::tests::encode::encode_condition;
use crate::compiled::flat::tests::encode::encode_interpolation;
use crate::compiled::flat::tests::encode::encode_lookup;
use crate::compiled::flat::tests::encode::encode_metadata;
use crate::compiled::flat::tests::encode::encode_source_files;
use crate::compiled::flat::tests::encode::encode_source_map;
use crate::compiled::flat::tests::encode::encode_text_rows;
use crate::compiled::flat::tests::packing::{body_pool_offset, place_rows};
use crate::compiled::{CompiledChoice, CompiledDialogue};

use super::super::super::tests::fixture::call;
use super::super::super::tests::packing::{schema_prefix, write_fixture};
use super::super::super::{
    availability_reason as reasons, condition, interpolation, lookup, metadata, source_files,
    source_map,
};
use super::super::{self as text_rows, CHOICE_TABLE, LINE_TABLE, ReferencedCounts};

pub(super) const COUNTS: ReferencedCounts = ReferencedCounts {
    blocks: 1,
    speakers: 1,
    metadata: 1,
    source_maps: 2,
};

pub(super) const WIDTHS: [u32; CHOICE_TABLE + 1] = schema_prefix();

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
    place(
        &mut lengths,
        source_files::SOURCE_FILE_TABLE,
        source_files::table_byte_lengths(&dialogue.sources).unwrap(),
    );
    lengths[source_files::SOURCE_MAP_TABLE] =
        source_map::table_byte_len(dialogue.source_maps.len()).unwrap();
    place(
        &mut lengths,
        metadata::METADATA_TABLE,
        metadata::table_byte_lengths(&dialogue.metadata).unwrap(),
    );
    place(
        &mut lengths,
        condition::ROOT_TABLE,
        condition::table_byte_lengths(roots).unwrap(),
    );
    place(
        &mut lengths,
        reasons::REASON_TABLE,
        reasons::table_byte_lengths(
            &dialogue.availability_reasons,
            &dialogue.condition_availability_reasons,
        )
        .unwrap(),
    );
    place(
        &mut lengths,
        interpolation::DESCRIPTOR_TABLE,
        interpolation::table_byte_lengths(&dialogue.lines, interpolation_choices).unwrap(),
    );
    place(
        &mut lengths,
        LINE_TABLE,
        text_rows::table_byte_lengths(dialogue.lines.len(), dialogue.choices.len()).unwrap(),
    );
    let offset = body_pool_offset(&WIDTHS, &lengths).unwrap();
    let mut pool = String::new();
    let sources = encode_source_files(&dialogue.sources, &mut pool, offset).unwrap();
    let spans = encode_source_map(&dialogue.source_maps, &dialogue.sources).unwrap();
    let metadata =
        encode_metadata(&dialogue.metadata, COUNTS.source_maps, &mut pool, offset).unwrap();
    let conditions = encode_condition(roots, &mut pool, offset).unwrap();
    let reasons = encode_availability_reason(
        &dialogue.availability_reasons,
        &dialogue.condition_availability_reasons,
        &mut pool,
        offset,
    )
    .unwrap();

    let prefix_len = pool.len();
    let texts =
        encode_interpolation(&dialogue.lines, interpolation_choices, &mut pool, offset).unwrap();
    let rows = encode_text_rows(&dialogue.lines, &dialogue.choices, &mut pool, offset).unwrap();
    let entries = dialogue
        .line_lookup
        .as_slice()
        .iter()
        .map(|entry| (entry.id.as_str(), entry.index.as_u32()));
    let lines = encode_lookup(entries, &mut pool, offset).unwrap();
    let entries = dialogue
        .choice_lookup
        .as_slice()
        .iter()
        .map(|entry| (entry.id.as_str(), entry.index.as_u32()));
    let choices = encode_lookup(entries, &mut pool, offset).unwrap();

    let mut tables: [&[u8]; WIDTHS.len()] = [&[]; WIDTHS.len()];
    tables[lookup::LINE_LOOKUP_TABLE] = &lines;
    tables[lookup::CHOICE_LOOKUP_TABLE] = &choices;
    place_rows(&mut tables, source_files::SOURCE_FILE_TABLE, &sources);
    tables[source_files::SOURCE_MAP_TABLE] = &spans;
    place_rows(&mut tables, metadata::METADATA_TABLE, &metadata);
    place_rows(&mut tables, condition::ROOT_TABLE, &conditions);
    place_rows(&mut tables, reasons::REASON_TABLE, &reasons);
    place_rows(&mut tables, interpolation::DESCRIPTOR_TABLE, &texts);
    place_rows(&mut tables, LINE_TABLE, &rows);
    (
        write_fixture(&WIDTHS, lengths, tables, &pool),
        pool.len() - prefix_len,
    )
}
