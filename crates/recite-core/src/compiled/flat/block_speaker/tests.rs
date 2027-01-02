use super::super::{scene_header::SceneHeaderView, source_map::SourceMap};
use std::{error::Error, fmt::Debug, ptr};

use crate::compiled::{
    CompiledAssetHeader, CompiledAssetId, CompiledSourceFile, CompiledSourceMapEntry,
    CompilerVersion, ContentFingerprint, SchemaFingerprint, SourceMapId,
};
use crate::{BlockId, SourcePosition, SourceSpan, SpeakerId};

use super::super::lookup::{self, LOOKUP_WIDTH};
use super::super::scene_header::{EncodedSceneHeader, SCENE_HEADER_WIDTHS};
use super::super::source_files::{self, SOURCE_FILE_WIDTHS};
use super::super::source_map::{self, SOURCE_MAP_WIDTH};
use super::super::{ENTRY_LEN, PREFIX_LEN, body_pool_offset, write};
use super::{
    BLOCK_LOOKUP_TABLE, BLOCK_SPEAKER_WIDTHS, BLOCK_TABLE, BLOCK_WIDTH, BlockIndex,
    BlockSpeakerError, BlockSpeakerRows, BlockView, CompiledBlock, CompiledSpeaker, Envelope,
    EnvelopeError, LookupError, MetadataIndex, MetadataRange, NO_SPEAKER, RowCounts, SPEAKER_TABLE,
    SPEAKER_WIDTH, SourceFileIndex, SourceMapIndex, SpeakerIndex, StatementIndex, StatementRange,
    encode, index, table_byte_lengths, wire_size, word,
};

const WIDTHS: [u32; 11] = [
    SCENE_HEADER_WIDTHS[0],
    SCENE_HEADER_WIDTHS[1],
    LOOKUP_WIDTH,
    LOOKUP_WIDTH,
    LOOKUP_WIDTH,
    SOURCE_FILE_WIDTHS[0],
    SOURCE_FILE_WIDTHS[1],
    SOURCE_FILE_WIDTHS[2],
    SOURCE_MAP_WIDTH,
    BLOCK_SPEAKER_WIDTHS[0],
    BLOCK_SPEAKER_WIDTHS[1],
];
const COUNTS: RowCounts = RowCounts {
    statements: super::StatementCount(4),
    metadata: 2,
};

fn must<T>(result: Result<T, impl Debug>) -> T {
    result.unwrap_or_else(|error| panic!("fixture failed: {error:?}"))
}

fn fixture(speaker_ids: [&str; 3]) -> Result<(Vec<u8>, [CompiledBlock; 2]), Box<dyn Error>> {
    let header = CompiledAssetHeader::messagepack_v0(
        CompilerVersion::new("compiler")?,
        CompiledAssetId::new("scene")?,
        SourceMapId::new("source")?,
        SchemaFingerprint::NoSchema,
    );
    let header = must(EncodedSceneHeader::encode(&header, BlockIndex::new(1)));
    let [record, digest] = header.tables();
    let fingerprint = ContentFingerprint::blake3([42; 32])?;
    let sources = [
        CompiledSourceFile {
            path: "z.recite".into(),
            fingerprint: fingerprint.clone(),
        },
        CompiledSourceFile {
            path: "a.recite".into(),
            fingerprint,
        },
    ];
    let maps = must(source_map::encode(
        &[CompiledSourceMapEntry {
            source_file: SourceFileIndex::new(0),
            span: SourceSpan::point("z.recite", SourcePosition::START),
        }],
        &sources,
    ));
    let blocks = [
        CompiledBlock {
            id: BlockId::new("ζ\0 ")?,
            source_file: SourceFileIndex::new(1),
            statements: StatementRange::new(StatementIndex::new(1), 3),
            metadata: MetadataRange::new(MetadataIndex::new(0), 2),
            default_speaker: Some(SpeakerIndex::new(1)),
            source_map: SourceMapIndex::new(0),
        },
        CompiledBlock {
            id: BlockId::new("Alpha")?,
            source_file: SourceFileIndex::new(0),
            statements: StatementRange::new(StatementIndex::new(4), 0),
            metadata: MetadataRange::new(MetadataIndex::new(2), 0),
            default_speaker: None,
            source_map: SourceMapIndex::new(0),
        },
    ];
    let [first, second, third] = speaker_ids;
    let speakers = [
        CompiledSpeaker {
            id: SpeakerId::new(first)?,
        },
        CompiledSpeaker {
            id: SpeakerId::new(second)?,
        },
        CompiledSpeaker {
            id: SpeakerId::new(third)?,
        },
    ];

    let [files, digests, order] = must(source_files::table_byte_lengths(&sources));
    let [block_len, speaker_len] = must(table_byte_lengths(blocks.len(), speakers.len()));
    let offset = must(body_pool_offset(
        &WIDTHS,
        &[
            record.len(),
            digest.len(),
            must(lookup::lookup_byte_len(blocks.len())),
            0,
            0,
            files,
            digests,
            order,
            maps.len(),
            block_len,
            speaker_len,
        ],
    ));
    let mut pool = String::new();
    let [files, digests, order] = must(source_files::encode(&sources, &mut pool, offset));
    let [block_rows, speaker_rows] = must(encode(&blocks, &speakers, &mut pool, offset));
    let block_lookup = must(lookup::encode(
        [(blocks[1].id.as_str(), 1), (blocks[0].id.as_str(), 0)].into_iter(),
        &mut pool,
        offset,
    ));
    let bytes = must(write(
        &WIDTHS,
        &[
            record,
            digest,
            &block_lookup,
            &[],
            &[],
            &files,
            &digests,
            &order,
            &maps,
            &block_rows,
            &speaker_rows,
        ],
        &pool,
        &header.header_strings,
    ));
    Ok((bytes, blocks))
}

fn table_start(bytes: &[u8], ordinal: usize) -> usize {
    let Some(offset) = word(bytes, PREFIX_LEN + ENTRY_LEN * ordinal) else {
        panic!("missing fixture table {ordinal}");
    };
    must(index(offset))
}

fn assert_rejected(bytes: &[u8], error: BlockSpeakerError) {
    let envelope = must(Envelope::read(bytes, &WIDTHS));
    assert_eq!(read_rows(&envelope).unwrap_err(), error);
}

#[test]
fn borrows_ids_and_keeps_source_order_spelling_and_optional_speaker() -> Result<(), Box<dyn Error>>
{
    let speaker_ids = [" 語 ", "A\0B", " 語 "];
    let (bytes, expected) = fixture(speaker_ids)?;
    let envelope = must(Envelope::read(&bytes, &WIDTHS));
    let rows = must(read_rows(&envelope));
    for (ordinal, block) in (0..).zip(expected) {
        let view = must(rows.block(BlockIndex::new(ordinal)));
        assert_eq!(
            view,
            BlockView {
                id: block.id.as_str(),
                source_file: block.source_file,
                statements: block.statements,
                metadata: block.metadata,
                default_speaker: block.default_speaker,
                source_map: block.source_map,
            }
        );
        assert_eq!(rows.block_lookup.find(view.id), Some(ordinal));
    }
    for (ordinal, id) in (0..).zip(speaker_ids) {
        assert_eq!(must(rows.speaker(SpeakerIndex::new(ordinal))), id);
    }
    let block_offset = table_start(&bytes, BLOCK_TABLE);
    let Some(offset) = word(&bytes, block_offset) else {
        panic!("missing block ID offset")
    };
    assert!(ptr::eq(
        must(rows.block(BlockIndex::new(0))).id.as_ptr(),
        bytes[must(index(offset))..].as_ptr()
    ));
    assert_eq!(
        rows.block(BlockIndex::new(2)),
        Err(BlockSpeakerError::Table)
    );
    assert_eq!(
        rows.speaker(SpeakerIndex::new(3)),
        Err(BlockSpeakerError::Table)
    );
    Ok(())
}

#[test]
fn rejects_out_of_bounds_indices_and_ranges() -> Result<(), Box<dyn Error>> {
    let (bytes, _) = fixture(["B", "A", "C"])?;
    let block = table_start(&bytes, BLOCK_TABLE);
    let header = table_start(&bytes, 0);
    for (at, value, error) in [
        (header + 12, 2, BlockSpeakerError::DefaultBlock),
        (block + 8, 2, BlockSpeakerError::SourceFile),
        (block + 12, u32::MAX, BlockSpeakerError::Statements),
        (block + 16, 4, BlockSpeakerError::Statements),
        (block + 24, 3, BlockSpeakerError::Metadata),
        (block + 28, 3, BlockSpeakerError::Speaker),
        (block + 32, 1, BlockSpeakerError::SourceMap),
        (
            block + must(index(BLOCK_WIDTH)) + 20,
            3,
            BlockSpeakerError::Metadata,
        ),
    ] {
        let mut changed = bytes.clone();
        changed[at..at + 4].copy_from_slice(&value.to_le_bytes());
        assert_rejected(&changed, error);
    }
    Ok(())
}

#[test]
fn checks_lookup_targets_against_block_rows() -> Result<(), Box<dyn Error>> {
    let (bytes, _) = fixture(["B", "A", "C"])?;
    let target = table_start(&bytes, BLOCK_LOOKUP_TABLE) + 8;
    for (index, error) in [
        (0_u32, LookupError::TargetId),
        (2, LookupError::TargetIndex),
    ] {
        let mut changed = bytes.clone();
        changed[target..target + 4].copy_from_slice(&index.to_le_bytes());
        assert_rejected(&changed, BlockSpeakerError::Lookup(error));
    }
    Ok(())
}

#[test]
fn rejects_invalid_or_blank_borrowed_ids() -> Result<(), Box<dyn Error>> {
    let (bytes, _) = fixture([" 語 ", "A", "C"])?;
    let speaker = table_start(&bytes, SPEAKER_TABLE);
    let Some(offset) = word(&bytes, speaker) else {
        panic!("missing speaker ID offset")
    };
    let Some(header_offset) = word(&bytes, 28) else {
        panic!("missing header pool offset")
    };
    for (at, value) in [
        (speaker, offset + 2),
        (speaker, header_offset),
        (speaker + 4, 1),
        (speaker + 4, 0),
        (speaker + 4, u32::MAX),
    ] {
        let mut changed = bytes.clone();
        changed[at..at + 4].copy_from_slice(&value.to_le_bytes());
        assert_rejected(&changed, BlockSpeakerError::Id);
    }

    let mut changed = bytes;
    // Keep the lookup and row spelling equal while making the block ID invalid.
    let block = table_start(&changed, BLOCK_TABLE) + must(index(BLOCK_WIDTH));
    let lookup = table_start(&changed, BLOCK_LOOKUP_TABLE);
    for row in [block, lookup] {
        let Some(offset) = word(&changed, row) else {
            panic!("missing block ID offset")
        };
        let offset = must(index(offset));
        changed[offset..offset + "Alpha".len()].fill(b' ');
    }
    assert_rejected(&changed, BlockSpeakerError::Id);
    Ok(())
}

#[test]
fn rejects_repeated_long_references_over_the_body_byte_budget() -> Result<(), Box<dyn Error>> {
    let long_id = format!("{}語", " ".repeat(4096));
    let (mut bytes, _) = fixture([&long_id, "A", "C"])?;
    let speaker = table_start(&bytes, SPEAKER_TABLE);
    let width = must(index(SPEAKER_WIDTH));
    bytes.copy_within(speaker..speaker + width, speaker + width);
    assert_rejected(&bytes, BlockSpeakerError::StringBudget);
    Ok(())
}

#[test]
fn writer_checks_sizes_and_rolls_back_pool_on_failure() -> Result<(), Box<dyn Error>> {
    let (_, mut blocks) = fixture(["B", "A", "C"])?;
    for counts in [[must(index(u32::MAX)), 0], [0, must(index(u32::MAX))]] {
        assert_eq!(
            table_byte_lengths(counts[0], counts[1]),
            Err(EnvelopeError::Size)
        );
    }
    let mut pool = String::from("prior");
    let offset = u32::MAX - must(wire_size(pool.len() + blocks[0].id.as_str().len()));
    assert_eq!(
        encode(&blocks, &[], &mut pool, offset),
        Err(EnvelopeError::Size)
    );
    assert_eq!(pool, "prior");
    blocks[1].default_speaker = Some(SpeakerIndex::new(NO_SPEAKER));
    assert_eq!(
        encode(&blocks, &[], &mut pool, 0),
        Err(EnvelopeError::Table)
    );
    assert_eq!(pool, "prior");
    Ok(())
}

fn read_rows<'a>(envelope: &Envelope<'a>) -> Result<BlockSpeakerRows<'a>, BlockSpeakerError> {
    let header = SceneHeaderView::read(envelope).unwrap();
    let mut remaining = envelope.body_strings.len();
    let source_map = SourceMap::read(envelope, &mut remaining).unwrap();
    BlockSpeakerRows::read(envelope, COUNTS, &header, &source_map, &mut remaining)
}
