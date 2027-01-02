pub(super) mod encode;
use std::ptr;

use super::{Envelope, EnvelopeError, MAX_TABLES, Table, aligned_table_start, write};

const WIDTHS: &[u32] = &[3, 2, 1];
const TABLES: &[&[u8]] = &[b"abc", b"", b"de"];
const BODY: &str = "café";
const HEADER: &str = "scene α";

fn fixture() -> Result<Vec<u8>, EnvelopeError> {
    write(WIDTHS, TABLES, BODY, HEADER)
}

fn set_word(bytes: &mut [u8], offset: usize, value: u32) {
    bytes[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
}

#[test]
fn roundtrip_borrows_canonical_tables_and_pool() -> Result<(), EnvelopeError> {
    let bytes = fixture()?;
    assert_eq!(&bytes[..8], b"RECITEF\0");
    assert_eq!(
        &bytes[8..40],
        &[
            1, 0, 0, 0, // version
            0, 0, 0, 0, // features
            3, 0, 0, 0, // table count
            98, 0, 0, 0, // pool offset
            13, 0, 0, 0, // pool length
            103, 0, 0, 0, // header offset
            0, 0, 0, 0, 0, 0, 0, 0,
        ]
    );
    assert_eq!(
        &bytes[40..56],
        &[88, 0, 0, 0, 3, 0, 0, 0, 1, 0, 0, 0, 3, 0, 0, 0]
    );
    assert_eq!(
        &bytes[56..72],
        &[96, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 2, 0, 0, 0]
    );
    assert_eq!(
        &bytes[72..88],
        &[96, 0, 0, 0, 2, 0, 0, 0, 2, 0, 0, 0, 1, 0, 0, 0]
    );
    assert_eq!(&bytes[91..96], &[0; 5]);

    let envelope = Envelope::read(&bytes, WIDTHS)?;
    assert_eq!(envelope.pool_offset, 98);
    assert_eq!(envelope.body_strings, BODY);
    assert_eq!(envelope.header_strings, HEADER);
    assert!(ptr::eq(envelope.body_strings.as_bytes(), &bytes[98..103]));
    assert!(ptr::eq(envelope.header_strings.as_bytes(), &bytes[103..]));
    for (ordinal, (rows, count, width)) in [(88..91, 1, 3), (96..96, 0, 2), (96..98, 2, 1)]
        .into_iter()
        .enumerate()
    {
        let expected = &bytes[rows];
        let Some(table) = envelope.table(ordinal) else {
            panic!("missing table {ordinal}");
        };
        assert!(ptr::eq(table.rows, expected));
        assert_eq!(
            table,
            Table {
                rows: TABLES[ordinal],
                row_count: count,
                row_width: width,
            }
        );
    }
    assert_eq!(envelope.table(3), None);
    assert_eq!(envelope.table(usize::MAX), None);
    Ok(())
}

#[test]
fn roundtrips_empty_directory_tables_and_pool() -> Result<(), EnvelopeError> {
    for (widths, tables) in [(&[][..], &[][..]), (&[1, 2][..], &[&[][..], &[][..]][..])] {
        let bytes = write(widths, tables, "", "")?;
        let envelope = Envelope::read(&bytes, widths)?;
        assert_eq!(usize::try_from(envelope.pool_offset), Ok(bytes.len()));
        assert_eq!(envelope.body_strings, "");
        assert_eq!(envelope.header_strings, "");
        for (ordinal, &width) in widths.iter().enumerate() {
            assert_eq!(
                envelope.table(ordinal),
                Some(Table {
                    rows: &[],
                    row_count: 0,
                    row_width: width,
                })
            );
        }
        assert_eq!(envelope.table(widths.len()), None);
    }
    Ok(())
}

#[test]
fn replacing_header_suffix_preserves_tables_and_body_strings() -> Result<(), EnvelopeError> {
    let mut original = fixture()?;
    for replacement in ["", "a longer scene header 🐈"] {
        original.truncate(103);
        original.extend_from_slice(replacement.as_bytes());
        set_word(
            &mut original,
            24,
            u32::try_from(BODY.len() + replacement.len()).map_err(|_| EnvelopeError::Size)?,
        );
        assert_eq!(original, write(WIDTHS, TABLES, BODY, replacement)?);
        let envelope = Envelope::read(&original, WIDTHS)?;
        assert_eq!(envelope.header_strings, replacement);
        assert_eq!(envelope.body_strings, BODY);
    }
    Ok(())
}

#[test]
fn reads_from_an_unaligned_input_pointer() -> Result<(), EnvelopeError> {
    #[repr(align(8))]
    struct Aligned([u8; 128]);

    let bytes = fixture()?;
    let mut storage = Aligned([0; 128]);
    let input = &mut storage.0[1..=bytes.len()];
    input.copy_from_slice(&bytes);
    let envelope = Envelope::read(input, WIDTHS)?;
    assert_eq!(envelope.table(0).map(|table| table.rows), Some(&b"abc"[..]));
    assert_eq!(envelope.header_strings, HEADER);
    Ok(())
}

#[test]
fn rejects_every_truncation_and_trailing_byte() -> Result<(), EnvelopeError> {
    let mut bytes = fixture()?;
    for end in 0..bytes.len() {
        assert!(
            Envelope::read(&bytes[..end], WIDTHS).is_err(),
            "length {end}"
        );
    }
    bytes.push(0);
    assert_eq!(
        Envelope::read(&bytes, WIDTHS).err(),
        Some(EnvelopeError::Pool)
    );
    Ok(())
}

#[test]
fn rejects_hostile_prefix_and_directory_fields() -> Result<(), EnvelopeError> {
    let bytes = fixture()?;
    for (offset, value, error) in [
        (0, 0, EnvelopeError::Prefix),
        (8, 2, EnvelopeError::Version(2)),
        (12, 1 << 31, EnvelopeError::Features),
        (16, 2, EnvelopeError::Directory),
        (16, u32::MAX, EnvelopeError::Directory),
        (32, 1, EnvelopeError::Prefix),
        (36, 1, EnvelopeError::Prefix),
        (40, 80, EnvelopeError::Table),      // directory overlap
        (40, 89, EnvelopeError::Table),      // unaligned table
        (40, 96, EnvelopeError::Table),      // extra aligned gap
        (44, 4, EnvelopeError::Table),       // length disagrees with row count
        (48, u32::MAX, EnvelopeError::Size), // row count times width overflows
        (52, 1, EnvelopeError::Table),       // width disagrees with schema
        (56, 88, EnvelopeError::Table),      // empty table at noncanonical offset
        (72, 88, EnvelopeError::Table),      // table overlap
        (20, 97, EnvelopeError::Pool),       // pool overlap
        (20, 99, EnvelopeError::Pool),       // gap before pool
        (24, u32::MAX, EnvelopeError::Size), // pool end overflows
        (28, 97, EnvelopeError::Pool),       // header starts before pool
        (28, 102, EnvelopeError::Pool),      // header bisects UTF-8 code point
        (28, 112, EnvelopeError::Pool),      // header starts past EOF
    ] {
        let mut hostile = bytes.clone();
        set_word(&mut hostile, offset, value);
        assert_eq!(
            Envelope::read(&hostile, WIDTHS).err(),
            Some(error),
            "field at byte {offset} with value {value}"
        );
    }
    Ok(())
}

#[test]
fn rejects_nonzero_padding_and_invalid_pool_utf8() -> Result<(), EnvelopeError> {
    let bytes = fixture()?;
    for (offset, error) in [
        (91, EnvelopeError::Padding),
        (98, EnvelopeError::Pool),
        (103, EnvelopeError::Pool),
    ] {
        let mut hostile = bytes.clone();
        hostile[offset] = 0xff;
        assert_eq!(Envelope::read(&hostile, WIDTHS).err(), Some(error));
    }
    Ok(())
}

#[test]
fn rejects_table_extents_past_eof_or_u32() -> Result<(), EnvelopeError> {
    for (len, error) in [(16, EnvelopeError::Table), (u32::MAX, EnvelopeError::Size)] {
        let mut hostile = fixture()?;
        set_word(&mut hostile, 76, len);
        set_word(&mut hostile, 80, len);
        assert_eq!(Envelope::read(&hostile, WIDTHS).err(), Some(error));
    }
    assert_eq!(aligned_table_start(u32::MAX - 7), Ok(u32::MAX - 7));
    assert_eq!(aligned_table_start(u32::MAX - 6), Err(EnvelopeError::Size));
    Ok(())
}

#[test]
fn bounds_schema_and_rejects_incomplete_rows() -> Result<(), EnvelopeError> {
    let bytes = fixture()?;
    for schema in [&[0][..], &[1; MAX_TABLES + 1][..]] {
        assert_eq!(
            Envelope::read(&bytes, schema).err(),
            Some(EnvelopeError::Schema)
        );
        assert_eq!(write(schema, &[], "", ""), Err(EnvelopeError::Schema));
    }
    let widths = [1; MAX_TABLES];
    let tables = [&[][..]; MAX_TABLES];
    let full = write(&widths, &tables, "", "")?;
    assert_eq!(Envelope::read(&full, &widths)?.table(MAX_TABLES), None);
    assert_eq!(write(&[1], &[], "", ""), Err(EnvelopeError::Directory));
    assert_eq!(write(&[2], &[b"abc"], "", ""), Err(EnvelopeError::Table));
    Ok(())
}

pub(super) mod fixture;

pub(super) mod packing;
