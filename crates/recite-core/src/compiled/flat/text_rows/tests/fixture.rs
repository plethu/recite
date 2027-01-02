use crate::ast::InterpolationType;
use crate::compiled::{
    BlockIndex, BlockLookupEntry, BlockLookupTable, ChoiceIndex, ChoiceLookupEntry,
    ChoiceLookupTable, CompiledAssetHeader, CompiledAssetId, CompiledAvailabilityReason,
    CompiledBlock, CompiledChoice, CompiledChoiceEcho, CompiledConditionCall,
    CompiledConditionExpression, CompiledDialogue, CompiledDialoguePayload, CompiledDivertTarget,
    CompiledInterpolationBinding, CompiledInterpolationMode, CompiledLine, CompiledMetadataEntry,
    CompiledSourceFile, CompiledSourceMapEntry, CompiledSpeaker, CompilerVersion, LineIndex,
    LineLookupEntry, LineLookupTable, MetadataIndex, MetadataRange, SchemaFingerprint,
    SourceFileIndex, SourceMapId, SourceMapIndex, SpeakerIndex, StatementIndex, StatementRange,
    canonical_source_fingerprint,
};
use crate::{ScalarValue, SourcePosition, SourceSpan};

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

pub(super) fn call(function: &str) -> CompiledConditionCall {
    CompiledConditionCall {
        function: function.into(),
        args: vec![],
    }
}

pub(in crate::compiled::tests::flat) fn payload() -> CompiledDialoguePayload {
    let metadata = MetadataRange::new(MetadataIndex::new(0), 1);
    let empty_metadata = MetadataRange::new(MetadataIndex::new(1), 0);
    let first = SourceMapIndex::new(0);
    let second = SourceMapIndex::new(1);
    let path = "scenes/door.recite";
    let lines = vec![
        CompiledLine {
            id: "鍵".try_into().unwrap(),
            source_text: "{literal} One key".into(),
            authored_source_text: r"\{literal\} One key".into(),
            plural_source_text: Some("{count} keys".into()),
            authored_plural_source_text: Some("{count} keys".into()),
            interpolation_bindings: vec![CompiledInterpolationBinding {
                name: "count".into(),
                value: "keys".into(),
                value_type: InterpolationType::Integer,
            }],
            interpolation_mode: CompiledInterpolationMode::Current,
            speaker: Some(SpeakerIndex::new(0)),
            metadata,
            source_map: second,
        },
        CompiledLine {
            id: "  a  ".try_into().unwrap(),
            source_text: "legacy {".into(),
            authored_source_text: "legacy {".into(),
            plural_source_text: None,
            authored_plural_source_text: None,
            interpolation_bindings: vec![],
            interpolation_mode: CompiledInterpolationMode::Legacy,
            speaker: None,
            metadata: empty_metadata,
            source_map: first,
        },
    ];
    let mut choices = ["z", "b", "c"]
        .map(|id| CompiledChoice {
            id: id.try_into().unwrap(),
            source_text: "Open the door".into(),
            authored_source_text: "Open the door".into(),
            interpolation_bindings: vec![],
            interpolation_mode: CompiledInterpolationMode::Current,
            metadata: empty_metadata,
            availability_requirement: None,
            availability_requirement_source_text: None,
            availability_reason_override: None,
            target: CompiledDivertTarget::End,
            echo: CompiledChoiceEcho::None,
            source_map: first,
        })
        .to_vec();
    choices[0].availability_requirement = Some(CompiledConditionExpression::Call(call("has_key")));
    choices[0].availability_requirement_source_text = Some(String::new());
    choices[0].target = CompiledDivertTarget::Block(BlockIndex::new(0));
    choices[0].echo = CompiledChoiceEcho::ExplicitLine(lines[0].id.clone());
    choices[0].metadata = metadata;
    choices[0].source_map = second;
    choices[1].source_text = "Ask {guide}".into();
    choices[1].authored_source_text = "Ask {guide}".into();
    choices[1].interpolation_bindings = vec![CompiledInterpolationBinding {
        name: "guide".into(),
        value: "speaker".into(),
        value_type: InterpolationType::String,
    }];
    choices[1].availability_requirement_source_text = Some("show keys".into());
    choices[1].availability_reason_override = Some("missing".try_into().unwrap());
    choices[1].echo = CompiledChoiceEcho::SelectedText;
    choices[2].source_text = "Leave }".into();
    choices[2].authored_source_text = "Leave }".into();
    choices[2].interpolation_mode = CompiledInterpolationMode::Legacy;
    choices[2].availability_requirement =
        Some(CompiledConditionExpression::Call(call("can_leave")));

    CompiledDialoguePayload {
        header: CompiledAssetHeader::messagepack_v0(
            CompilerVersion::new("0.0.1").unwrap(),
            CompiledAssetId::new("door.recitec").unwrap(),
            SourceMapId::new("door.recitec.map").unwrap(),
            SchemaFingerprint::NoSchema,
        ),
        default_block: BlockIndex::new(0),
        sources: vec![CompiledSourceFile {
            path: path.into(),
            fingerprint: canonical_source_fingerprint("door"),
        }],
        blocks: vec![CompiledBlock {
            id: "door".try_into().unwrap(),
            source_file: SourceFileIndex::new(0),
            statements: StatementRange::new(StatementIndex::new(0), 0),
            metadata: empty_metadata,
            default_speaker: None,
            source_map: first,
        }],
        statements: vec![],
        match_arms: vec![],
        block_lookup: BlockLookupTable::new(vec![BlockLookupEntry {
            id: "door".try_into().unwrap(),
            index: BlockIndex::new(0),
        }])
        .unwrap(),
        line_lookup: LineLookupTable::new(
            [1, 0]
                .map(|i| LineLookupEntry {
                    id: lines[i].id.clone(),
                    index: LineIndex::new(u32::try_from(i).unwrap()),
                })
                .into(),
        )
        .unwrap(),
        choice_lookup: ChoiceLookupTable::new(
            [1, 2, 0]
                .map(|i| ChoiceLookupEntry {
                    id: choices[i].id.clone(),
                    index: ChoiceIndex::new(u32::try_from(i).unwrap()),
                })
                .into(),
        )
        .unwrap(),
        lines,
        choices,
        availability_reasons: vec![CompiledAvailabilityReason {
            id: "missing".try_into().unwrap(),
            template: "Find a key".into(),
        }],
        condition_availability_reasons: vec![],
        speakers: vec![CompiledSpeaker {
            id: "guide".try_into().unwrap(),
        }],
        metadata: vec![CompiledMetadataEntry {
            key: "scene".into(),
            value: ScalarValue::from("door").into(),
            source_map: Some(second),
        }],
        effects: vec![],
        source_maps: [1, 4]
            .map(|line| CompiledSourceMapEntry {
                source_file: SourceFileIndex::new(0),
                span: SourceSpan::new(
                    path,
                    SourcePosition::new(line, 1).unwrap(),
                    Some(SourcePosition::new(line, 12).unwrap()),
                ),
            })
            .into(),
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
