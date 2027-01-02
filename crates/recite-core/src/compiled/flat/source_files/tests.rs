use std::{error::Error, ptr};

use crate::compiled::{ContentFingerprint, FingerprintAlgorithm, FingerprintDigest};

use super::super::lookup::LOOKUP_WIDTH;
use super::super::scene_header::SCENE_HEADER_WIDTHS;
use super::super::{body_pool_offset, write};
use super::{
    BLAKE3_DIGEST_LEN, CompiledSourceFile, DIGEST_WIDTH, Envelope, EnvelopeError, FILE_WIDTH,
    INDEX_WIDTH, SOURCE_DIGEST_TABLE, SOURCE_FILE_WIDTHS, SourceFileIndex, SourceFiles,
    SourceFilesError, encode, table_byte_lengths, table_lengths,
};

const WIDTHS: [u32; 8] = [
    SCENE_HEADER_WIDTHS[0],
    SCENE_HEADER_WIDTHS[1],
    LOOKUP_WIDTH,
    LOOKUP_WIDTH,
    LOOKUP_WIDTH,
    FILE_WIDTH,
    DIGEST_WIDTH,
    INDEX_WIDTH,
];

fn source(path: &str, algorithm: &str, bytes: &[u8]) -> Result<CompiledSourceFile, Box<dyn Error>> {
    Ok(CompiledSourceFile {
        path: path.to_owned(),
        fingerprint: ContentFingerprint::new(
            FingerprintAlgorithm::new(algorithm)?,
            FingerprintDigest::new(bytes)?,
        )?,
    })
}

fn write_files(tables: &[Vec<u8>; 3], pool: &str) -> Vec<u8> {
    let [files, digests, order] = tables;
    let bytes = write(
        &WIDTHS,
        &[&[], &[], &[], &[], &[], files, digests, order],
        pool,
        "header",
    );
    let Ok(bytes) = bytes else {
        panic!("fixture failed: {bytes:?}")
    };
    bytes
}

fn encode_files(sources: &[CompiledSourceFile]) -> (u32, String, [Vec<u8>; 3]) {
    let Ok([files, digests, order]) = table_byte_lengths(sources) else {
        panic!("fixture lengths failed");
    };
    let Ok(offset) = body_pool_offset(&WIDTHS, &[0, 0, 0, 0, 0, files, digests, order]) else {
        panic!("fixture layout failed");
    };
    let mut pool = String::from("pre");
    let tables = encode(sources, &mut pool, offset);
    let Ok(tables) = tables else {
        panic!("fixture encoding failed: {tables:?}")
    };
    assert_eq!([files, digests, order], tables.each_ref().map(Vec::len));
    pool.push_str("suffix");
    (offset, pool, tables)
}

#[test]
fn preserves_source_ordinals_and_borrows_strings_and_digest_bytes() -> Result<(), Box<dyn Error>> {
    let sources = [
        source("語.recite", "blake3", &[42; BLAKE3_DIGEST_LEN])?,
        source(" ", " custom 雑 ", &[0xff, 0, 0x80])?,
        source("é.recite", " custom 雑 ", &[7])?,
    ];
    let (_, pool, tables) = encode_files(&sources);
    let bytes = write_files(&tables, &pool);
    let Ok(envelope) = Envelope::read(&bytes, &WIDTHS) else {
        panic!("invalid envelope")
    };
    let Ok(files) = SourceFiles::read(&envelope, &mut envelope.body_strings.len()) else {
        panic!("invalid source files")
    };
    assert_eq!(SOURCE_FILE_WIDTHS, WIDTHS[5..]);
    assert_eq!(files.len(), 3);
    assert_eq!(
        tables[2],
        [
            1_u32.to_le_bytes(),
            2_u32.to_le_bytes(),
            0_u32.to_le_bytes()
        ]
        .concat()
    );
    assert!(files.get(SourceFileIndex::new(3)).is_none());

    let Some(digests) = envelope.table(SOURCE_DIGEST_TABLE) else {
        panic!("missing digest table")
    };
    let mut strings = &envelope.body_strings["pre".len()..];
    let mut bytes = digests.rows;
    for (ordinal, source) in (0..).zip(&sources) {
        let Some(view) = files.get(SourceFileIndex::new(ordinal)) else {
            panic!("missing source")
        };
        assert_eq!(view.path, source.path);
        assert_eq!(view.algorithm, source.fingerprint.algorithm().as_str());
        assert_eq!(view.digest, source.fingerprint.digest().as_bytes());
        let (path, rest) = strings.split_at(view.path.len());
        let (algorithm, rest) = rest.split_at(view.algorithm.len());
        let (digest, remaining) = bytes.split_at(view.digest.len());
        assert!(ptr::eq(view.path, path));
        assert!(ptr::eq(view.algorithm, algorithm));
        assert!(ptr::eq(view.digest, digest));
        strings = rest;
        bytes = remaining;
    }
    assert_eq!(strings, "suffix");
    assert_eq!(bytes, b"");
    Ok(())
}

fn assert_rejected(tables: &[Vec<u8>; 3], pool: &str, error: SourceFilesError) {
    let bytes = write_files(tables, pool);
    let Ok(envelope) = Envelope::read(&bytes, &WIDTHS) else {
        panic!("invalid envelope")
    };
    assert_eq!(
        SourceFiles::read(&envelope, &mut envelope.body_strings.len()).err(),
        Some(error)
    );
}

#[test]
fn rejects_wrong_index_count_target_order_and_repeated_paths() -> Result<(), Box<dyn Error>> {
    let sources = [source("z", "custom", &[1])?, source("a", "custom", &[2])?];
    let (_, pool, tables) = encode_files(&sources);
    for (order, error) in [
        (&[1_u32][..], SourceFilesError::Index),
        (&[1, 2], SourceFilesError::Index),
        (&[0, 1], SourceFilesError::Path),
        (&[1, 1], SourceFilesError::Path),
    ] {
        let mut changed = tables.clone();
        changed[2] = order
            .iter()
            .flat_map(|ordinal| ordinal.to_le_bytes())
            .collect();
        assert_rejected(&changed, &pool, error);
    }
    assert_rejected(&tables, &pool.replace('z', "a"), SourceFilesError::Path);

    let mut prefix = String::from("pre");
    let duplicate = [sources[0].clone(), sources[0].clone()];
    assert_eq!(
        encode(&duplicate, &mut prefix, 0),
        Err(SourceFilesError::Path)
    );
    let empty = [source("", "custom", &[1])?];
    assert_eq!(encode(&empty, &mut prefix, 0), Err(SourceFilesError::Path));
    assert_eq!(prefix, "pre");
    Ok(())
}

#[test]
fn rejects_noncanonical_and_invalid_references() -> Result<(), Box<dyn Error>> {
    let sources = [source("é", " custom", &[1])?, source("a", "custom", &[2])?];
    let (offset, pool, tables) = encode_files(&sources);
    let row = usize::try_from(FILE_WIDTH)?;
    for (at, value, error) in [
        (0, offset - 1, SourceFilesError::Range),
        (8, offset + 3, SourceFilesError::Range), // Algorithm overlaps path.
        (8, offset + 6, SourceFilesError::Range), // Gap before algorithm.
        (
            12,
            u32::MAX,
            SourceFilesError::Envelope(EnvelopeError::Size),
        ),
        (12, 100, SourceFilesError::Range), // Beyond body pool.
        (row, offset + 3, SourceFilesError::Range), // Reused string run.
        (row + 16, 0, SourceFilesError::Range), // Reused digest.
        (20, 3, SourceFilesError::Range),   // Out of bounds digest.
    ] {
        let mut changed = tables.clone();
        changed[0][at..at + 4].copy_from_slice(&value.to_le_bytes());
        assert_rejected(&changed, &pool, error);
    }
    let mut changed = tables.clone();
    // Keep the refs contiguous while moving the path start inside é.
    changed[0][..4].copy_from_slice(&(offset + 4).to_le_bytes());
    changed[0][4..8].copy_from_slice(&1_u32.to_le_bytes());
    assert_rejected(&changed, &pool, SourceFilesError::Range);

    let mut changed = tables;
    changed[1].push(0);
    assert_rejected(&changed, &pool, SourceFilesError::Range);
    Ok(())
}

#[test]
fn rejects_empty_paths_and_invalid_fingerprints() -> Result<(), Box<dyn Error>> {
    let (offset, pool, tables) = encode_files(&[source("a", "custom", &[1])?]);
    assert_rejected(
        &tables,
        &pool.replace("custom", "      "),
        SourceFilesError::Fingerprint,
    );
    assert_rejected(
        &tables,
        &pool.replace("custom", "blake3"),
        SourceFilesError::Fingerprint,
    );

    let mut changed = tables.clone();
    changed[0][20..24].copy_from_slice(&0_u32.to_le_bytes());
    assert_rejected(&changed, &pool, SourceFilesError::Fingerprint);
    let mut changed = tables;
    changed[0][0..8].copy_from_slice(&[(offset + 4).to_le_bytes(), 0_u32.to_le_bytes()].concat());
    assert_rejected(&changed, &pool, SourceFilesError::Path);
    Ok(())
}

#[test]
fn checks_length_arithmetic_and_rolls_back_pool_on_error() -> Result<(), Box<dyn Error>> {
    assert_eq!(
        table_lengths(u32::MAX / FILE_WIDTH + 1, [].into_iter()),
        Err(EnvelopeError::Size)
    );
    assert_eq!(
        table_lengths(2, [usize::try_from(u32::MAX)?, 1].into_iter()),
        Err(EnvelopeError::Size)
    );
    let mut pool = String::from("pre");
    let sources = [source("a", "custom", &[1])?];
    assert_eq!(
        encode(&sources, &mut pool, u32::MAX - 4),
        Err(SourceFilesError::Envelope(EnvelopeError::Size))
    );
    assert_eq!(pool, "pre");
    Ok(())
}
