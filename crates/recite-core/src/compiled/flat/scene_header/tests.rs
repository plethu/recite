use std::ptr;

use crate::compiled::{
    CompiledAssetId, CompiledValueError, CompilerVersion, ContentFingerprint, FingerprintAlgorithm,
    FingerprintDigest, SourceMapId,
};

use super::super::{Table, word, write};
use super::{
    BLAKE3_DIGEST_LEN, BlockIndex, CompiledAssetHeader, CompiledAssetHeaderView,
    EncodedSceneHeader, Envelope, SCENE_HEADER_WIDTHS, SceneHeaderError, SchemaFingerprint,
    SchemaFingerprintView,
};

const WIDTHS: &[u32] = &[SCENE_HEADER_WIDTHS[0], SCENE_HEADER_WIDTHS[1], 3, 2];
const BODY: &str = "line α\0語";
const DEFAULT_BLOCK: BlockIndex = BlockIndex::new(0x1234_5678);

fn header(
    schema: SchemaFingerprint,
    asset_id: &str,
    source_map_id: &str,
) -> Result<CompiledAssetHeader, CompiledValueError> {
    Ok(CompiledAssetHeader::messagepack_v0(
        CompilerVersion::new("編\0译器")?,
        CompiledAssetId::new(asset_id)?,
        SourceMapId::new(source_map_id)?,
        schema,
    ))
}

fn encode(header: &CompiledAssetHeader) -> EncodedSceneHeader<'_> {
    let result = EncodedSceneHeader::encode(header, DEFAULT_BLOCK);
    let Ok(encoded) = result else {
        panic!("failed to encode fixture: {:?}", result.err());
    };
    encoded
}

fn pack(widths: &[u32], tables: &[&[u8]], header_strings: &str) -> Vec<u8> {
    let result = write(widths, tables, BODY, header_strings);
    let Ok(bytes) = result else {
        panic!("failed to pack fixture: {result:?}");
    };
    bytes
}

fn pack_scene(encoded: &EncodedSceneHeader<'_>) -> Vec<u8> {
    let [record, digest] = encoded.tables();
    pack(
        WIDTHS,
        &[record, digest, b"abcdef", b""],
        &encoded.header_strings,
    )
}

fn envelope<'a>(bytes: &'a [u8], widths: &[u32]) -> Envelope<'a> {
    let result = Envelope::read(bytes, widths);
    let Ok(envelope) = result else {
        panic!("failed to read fixture envelope: {result:?}");
    };
    envelope
}

fn set_word(record: &mut [u8], offset: usize, value: u32) {
    record[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
}

#[test]
fn roundtrips_logical_v0_headers_and_borrows_strings_and_digest() -> Result<(), CompiledValueError>
{
    let raw_digest = [0xff, 0x00, 0xc0];
    let custom = ContentFingerprint::new(
        FingerprintAlgorithm::new("  le\0sha-é  ")?,
        FingerprintDigest::new(raw_digest)?,
    )?;

    for schema in [
        SchemaFingerprint::NoSchema,
        SchemaFingerprint::Fingerprint(ContentFingerprint::blake3([0xff; BLAKE3_DIGEST_LEN])?),
        SchemaFingerprint::Fingerprint(custom),
    ] {
        let header = header(schema, "  scène\0α  ", "表🗺")?;
        let encoded = encode(&header);
        let bytes = pack_scene(&encoded);
        let envelope = envelope(&bytes, WIDTHS);
        let schema_fingerprint = match &header.schema_fingerprint {
            SchemaFingerprint::NoSchema => SchemaFingerprintView::NoSchema,
            SchemaFingerprint::Fingerprint(fingerprint) => SchemaFingerprintView::Fingerprint {
                algorithm: fingerprint.algorithm().as_str(),
                digest: fingerprint.digest().as_bytes(),
            },
        };
        let expected = CompiledAssetHeaderView {
            format_version: header.format_version,
            compiler_compatibility_version: header.compiler_compatibility_version,
            primary_encoding: header.primary_encoding,
            inspection_encoding: header.inspection_encoding,
            compiler_version: header.compiler_version.as_str(),
            asset_id: header.asset_id.as_str(),
            source_map_id: header.source_map_id.as_str(),
            schema_fingerprint,
            default_block: DEFAULT_BLOCK,
        };
        let view = CompiledAssetHeaderView::read(&envelope);
        assert_eq!(view, Ok(expected));
        let Ok(view) = view else {
            panic!("failed to read scene header: {view:?}");
        };
        let suffix = envelope.header_strings;
        let compiler_end = view.compiler_version.len();
        let asset_end = compiler_end + view.asset_id.len();
        let source_map_end = asset_end + view.source_map_id.len();
        assert!(ptr::eq(view.compiler_version, &suffix[..compiler_end]));
        assert!(ptr::eq(view.asset_id, &suffix[compiler_end..asset_end]));
        assert!(ptr::eq(
            view.source_map_id,
            &suffix[asset_end..source_map_end]
        ));
        if let SchemaFingerprintView::Fingerprint { algorithm, digest } = view.schema_fingerprint {
            assert!(ptr::eq(algorithm, &suffix[source_map_end..]));
            assert!(
                envelope
                    .table(1)
                    .is_some_and(|table| ptr::eq(digest, table.rows))
            );
        }
    }
    Ok(())
}

#[test]
fn changing_scene_ids_keeps_table_and_body_offsets() -> Result<(), CompiledValueError> {
    let schema =
        SchemaFingerprint::Fingerprint(ContentFingerprint::blake3([9; BLAKE3_DIGEST_LEN])?);
    let original = header(schema.clone(), "a", "b")?;
    let replacement = header(schema, "scene 冬\0❄", "longer source map ID")?;
    let original_bytes = pack_scene(&encode(&original));
    let replacement_bytes = pack_scene(&encode(&replacement));

    assert_ne!(original_bytes.len(), replacement_bytes.len());
    assert_eq!(&original_bytes[40..104], &replacement_bytes[40..104]);
    assert_eq!(word(&original_bytes, 28), word(&replacement_bytes, 28));
    let original_envelope = envelope(&original_bytes, WIDTHS);
    let replacement_envelope = envelope(&replacement_bytes, WIDTHS);
    assert_eq!(
        original_envelope.pool_offset,
        replacement_envelope.pool_offset
    );
    assert_eq!(original_envelope.body_strings, BODY);
    assert_eq!(replacement_envelope.body_strings, BODY);
    assert_eq!(original_envelope.table(1), replacement_envelope.table(1));
    assert_eq!(
        replacement_envelope.table(2),
        Some(Table {
            rows: b"abcdef",
            row_count: 2,
            row_width: 3,
        })
    );
    assert_eq!(replacement_envelope.table(3), original_envelope.table(3));
    Ok(())
}

#[test]
fn rejects_missing_tables_and_invalid_widths_or_header_row_counts() -> Result<(), CompiledValueError>
{
    let header = header(SchemaFingerprint::NoSchema, "a", "b")?;
    let encoded = encode(&header);
    let [record, digest] = encoded.tables();
    let doubled = [record, record].concat();
    for (widths, tables) in [
        (&[][..], &[][..]),
        (&WIDTHS[..1], &[record][..]),
        (&WIDTHS[..2], &[&[][..], digest][..]),
        (&WIDTHS[..2], &[doubled.as_slice(), digest][..]),
        (&[16, 1][..], &[record, digest][..]),
        (&[32, 2][..], &[record, digest][..]),
    ] {
        let bytes = pack(widths, tables, &encoded.header_strings);
        assert_eq!(
            CompiledAssetHeaderView::read(&envelope(&bytes, widths)),
            Err(SceneHeaderError::Table)
        );
    }
    Ok(())
}

#[test]
fn rejects_unknown_flags_versions_and_hostile_string_extents() -> Result<(), CompiledValueError> {
    let header = header(SchemaFingerprint::NoSchema, "a", "b")?;
    let encoded = encode(&header);
    assert_eq!(
        encoded.header_bytes,
        [
            0, 0, 0, 0, // format
            0, 0, 0, 0, // compiler compatibility
            0, 0, 0, 0, // flags
            0x78, 0x56, 0x34, 0x12, // default block
            10, 0, 0, 0, // compiler version length
            1, 0, 0, 0, // asset ID length
            1, 0, 0, 0, // source map ID length
            0, 0, 0, 0, // algorithm length
        ]
    );
    let widths = &SCENE_HEADER_WIDTHS;
    for (offset, value, error) in [
        (
            0,
            1,
            SceneHeaderError::Versions {
                format: 1,
                compatibility: 0,
            },
        ),
        (
            4,
            1,
            SceneHeaderError::Versions {
                format: 0,
                compatibility: 1,
            },
        ),
        (8, 2, SceneHeaderError::Flags),
        (8, u32::MAX, SceneHeaderError::Flags),
        (16, 1, SceneHeaderError::Strings), // Splits 編.
        (16, u32::MAX, SceneHeaderError::Strings),
        (20, 0, SceneHeaderError::Strings),
        (24, 2, SceneHeaderError::Strings),
        (28, u32::MAX, SceneHeaderError::Strings),
    ] {
        let mut record = encoded.header_bytes;
        set_word(&mut record, offset, value);
        let bytes = pack(widths, &[&record, b""], &encoded.header_strings);
        assert_eq!(
            CompiledAssetHeaderView::read(&envelope(&bytes, widths)),
            Err(error),
            "field at byte {offset} with value {value}",
        );
    }
    for suffix in [
        &encoded.header_strings[..encoded.header_strings.len() - 1],
        "編\0译器ab\0",
    ] {
        let bytes = pack(widths, &encoded.tables(), suffix);
        assert_eq!(
            CompiledAssetHeaderView::read(&envelope(&bytes, widths)),
            Err(SceneHeaderError::Strings)
        );
    }
    Ok(())
}

#[test]
fn rejects_empty_and_whitespace_only_required_strings() -> Result<(), CompiledValueError> {
    let header = header(SchemaFingerprint::NoSchema, "a", "b")?;
    let encoded = encode(&header);
    for field in 0..3 {
        for invalid in ["", " \u{2003}\t"] {
            let mut values = ["v", "a", "b"];
            values[field] = invalid;
            let mut record = encoded.header_bytes;
            for (offset, value) in [16, 20, 24].into_iter().zip(values) {
                let Ok(len) = u32::try_from(value.len()) else {
                    panic!("fixture string is too long");
                };
                set_word(&mut record, offset, len);
            }
            let bytes = pack(&SCENE_HEADER_WIDTHS, &[&record, b""], &values.concat());
            assert_eq!(
                CompiledAssetHeaderView::read(&envelope(&bytes, &SCENE_HEADER_WIDTHS)),
                Err(SceneHeaderError::Strings),
            );
        }
    }
    Ok(())
}

#[test]
fn rejects_inconsistent_schema_presence_and_invalid_fingerprints() -> Result<(), CompiledValueError>
{
    let header = header(SchemaFingerprint::NoSchema, "a", "b")?;
    let encoded = encode(&header);
    for (flags, algorithm, digest) in [
        (0, "", &b"x"[..]),
        (0, "custom", &b""[..]),
        (1, "", &b"x"[..]),
        (1, " \u{2003}", &b"x"[..]),
        (1, "custom", &b""[..]),
        (1, "blake3", &[0; BLAKE3_DIGEST_LEN - 1][..]),
        (1, "blake3", &[0; BLAKE3_DIGEST_LEN + 1][..]),
    ] {
        let mut record = encoded.header_bytes;
        set_word(&mut record, 8, flags);
        let Ok(len) = u32::try_from(algorithm.len()) else {
            panic!("fixture algorithm is too long");
        };
        set_word(&mut record, 28, len);
        let suffix = [&encoded.header_strings, algorithm].concat();
        let bytes = pack(&SCENE_HEADER_WIDTHS, &[&record, digest], &suffix);
        assert_eq!(
            CompiledAssetHeaderView::read(&envelope(&bytes, &SCENE_HEADER_WIDTHS)),
            Err(SceneHeaderError::Fingerprint),
            "flags {flags}, algorithm {algorithm:?}, digest length {}",
            digest.len(),
        );
    }
    Ok(())
}

#[test]
fn encoder_rejects_unsupported_versions() -> Result<(), CompiledValueError> {
    let mut header = header(SchemaFingerprint::NoSchema, "a", "b")?;
    let v0_format = header.format_version;
    header.format_version = 1;
    assert_eq!(
        EncodedSceneHeader::encode(&header, DEFAULT_BLOCK).err(),
        Some(SceneHeaderError::Versions {
            format: 1,
            compatibility: 0
        })
    );
    header.format_version = v0_format;
    header.compiler_compatibility_version = 1;
    assert_eq!(
        EncodedSceneHeader::encode(&header, DEFAULT_BLOCK).err(),
        Some(SceneHeaderError::Versions {
            format: 0,
            compatibility: 1
        })
    );
    Ok(())
}
