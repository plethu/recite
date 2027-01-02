use std::{error::Error, ptr};

use crate::{SourceSpan, compiled::ContentFingerprint};

use super::super::lookup::LOOKUP_WIDTH;
use super::super::scene_header::SCENE_HEADER_WIDTHS;
use super::super::source_files::{self, SOURCE_FILE_WIDTHS};
use super::super::{body_pool_offset, write};
use super::{
    CompiledSourceFile, CompiledSourceMapEntry, Envelope, EnvelopeError, SOURCE_MAP_WIDTH,
    SourceFileIndex, SourceMap, SourceMapEntryView, SourceMapError, SourceMapIndex, SourcePosition,
    encode, table_byte_len,
};

const WIDTHS: [u32; 9] = [
    SCENE_HEADER_WIDTHS[0],
    SCENE_HEADER_WIDTHS[1],
    LOOKUP_WIDTH,
    LOOKUP_WIDTH,
    LOOKUP_WIDTH,
    SOURCE_FILE_WIDTHS[0],
    SOURCE_FILE_WIDTHS[1],
    SOURCE_FILE_WIDTHS[2],
    SOURCE_MAP_WIDTH,
];

fn source(path: &str) -> Result<CompiledSourceFile, Box<dyn Error>> {
    Ok(CompiledSourceFile {
        path: path.to_owned(),
        fingerprint: ContentFingerprint::blake3([42; 32])?,
    })
}

fn envelope_bytes(sources: &[CompiledSourceFile], maps: &[u8]) -> Vec<u8> {
    let Ok([files, digests, order]) = source_files::table_byte_lengths(sources) else {
        panic!("fixture lengths failed");
    };
    let Ok(offset) = body_pool_offset(&WIDTHS, &[0, 0, 0, 0, 0, files, digests, order, maps.len()])
    else {
        panic!("fixture layout failed");
    };
    let mut pool = String::new();
    let Ok([files, digests, order]) = source_files::encode(sources, &mut pool, offset) else {
        panic!("fixture source files failed");
    };
    let bytes = write(
        &WIDTHS,
        &[&[], &[], &[], &[], &[], &files, &digests, &order, maps],
        &pool,
        "",
    );
    let Ok(bytes) = bytes else {
        panic!("fixture envelope failed: {bytes:?}")
    };
    bytes
}

#[test]
fn derives_filename_from_original_ordinal_and_keeps_optional_inclusive_end()
-> Result<(), Box<dyn Error>> {
    let files = [source("語.recite")?, source("a.recite")?];
    let first = SourceFileIndex::new(0);
    let second = SourceFileIndex::new(1);
    let last = SourcePosition::new(u32::MAX, u32::MAX)?;
    let entries = [
        CompiledSourceMapEntry {
            source_file: second,
            span: SourceSpan::point("a.recite", last),
        },
        CompiledSourceMapEntry {
            source_file: first,
            span: SourceSpan::new(
                "語.recite",
                SourcePosition::START,
                Some(SourcePosition::START),
            ),
        },
        CompiledSourceMapEntry {
            source_file: first,
            span: SourceSpan::new(
                "語.recite",
                SourcePosition::new(2, 9)?,
                Some(SourcePosition::new(3, 1)?),
            ),
        },
    ];
    let Ok(rows) = encode(&entries, &files) else {
        panic!("fixture rows failed")
    };
    assert_eq!(&rows[12..20], &[0; 8]);
    assert_eq!(Ok(rows.len()), table_byte_len(entries.len()));
    let bytes = envelope_bytes(&files, &rows);
    let Ok(envelope) = Envelope::read(&bytes, &WIDTHS) else {
        panic!("invalid envelope")
    };
    let Ok(map) = SourceMap::read(&envelope, &mut envelope.body_strings.len()) else {
        panic!("invalid source map")
    };
    assert_eq!(map.len(), 3);
    for (ordinal, entry) in (0..).zip(entries) {
        let Ok(view) = map.get(SourceMapIndex::new(ordinal)) else {
            panic!("missing entry")
        };
        assert_eq!(
            view,
            SourceMapEntryView {
                source_file: entry.source_file,
                file: &entry.span.file,
                start: entry.span.start,
                end: entry.span.end,
            }
        );
        let Some(source) = map.sources().get(entry.source_file) else {
            panic!("missing file")
        };
        assert!(ptr::eq(view.file, source.path));
    }
    assert_eq!(map.get(SourceMapIndex::new(3)), Err(SourceMapError::Table));
    Ok(())
}

#[test]
fn rejects_invalid_source_ordinals_and_malformed_positions() -> Result<(), Box<dyn Error>> {
    let files = [source("a")?];
    for (row, error) in [
        ([1_u32, 1, 1, 0, 0], SourceMapError::Source),
        ([u32::MAX, 1, 1, 0, 0], SourceMapError::Source),
        ([0, 0, 1, 0, 0], SourceMapError::Position),
        ([0, 1, 0, 0, 0], SourceMapError::Position),
        ([0, 1, 1, 0, 1], SourceMapError::Position),
        ([0, 1, 1, 1, 0], SourceMapError::Position),
        ([0, 2, 1, 1, 99], SourceMapError::Position),
        ([0, 2, 2, 2, 1], SourceMapError::Position),
    ] {
        let rows = row.map(u32::to_le_bytes).concat();
        let bytes = envelope_bytes(&files, &rows);
        let Ok(envelope) = Envelope::read(&bytes, &WIDTHS) else {
            panic!("invalid envelope")
        };
        assert_eq!(
            SourceMap::read(&envelope, &mut envelope.body_strings.len()).err(),
            Some(error),
            "{row:?}"
        );
    }
    Ok(())
}

#[test]
fn rejects_inconsistent_input_spans_and_overflowing_map_lengths() -> Result<(), Box<dyn Error>> {
    let files = [source("a")?];
    for (source_file, span, error) in [
        (
            0,
            SourceSpan::point("b", SourcePosition::START),
            SourceMapError::Source,
        ),
        (
            1,
            SourceSpan::point("a", SourcePosition::START),
            SourceMapError::Source,
        ),
        (
            0,
            SourceSpan::new("a", SourcePosition::new(2, 1)?, Some(SourcePosition::START)),
            SourceMapError::Position,
        ),
    ] {
        let entry = CompiledSourceMapEntry {
            source_file: SourceFileIndex::new(source_file),
            span,
        };
        assert_eq!(encode(&[entry], &files), Err(error));
    }
    assert_eq!(
        table_byte_len(usize::try_from(u32::MAX / SOURCE_MAP_WIDTH + 1)?),
        Err(EnvelopeError::Size)
    );
    Ok(())
}

#[test]
fn accepts_empty_source_tables() {
    let bytes = envelope_bytes(&[], &[]);
    let Ok(envelope) = Envelope::read(&bytes, &WIDTHS) else {
        panic!("invalid envelope")
    };
    let Ok(map) = SourceMap::read(&envelope, &mut envelope.body_strings.len()) else {
        panic!("invalid source map")
    };
    assert_eq!(map.sources().len(), 0);
    assert_eq!(map.len(), 0);
}
