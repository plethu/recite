use std::ptr;

use super::super::source_map::SOURCE_MAP_WIDTH;
use super::super::{ENTRY_LEN, PREFIX_LEN, body_pool_offset, word, write};
use super::{
    CompiledMetadataEntry, Envelope, EnvelopeError, METADATA_SCALARS_TABLE, METADATA_TABLE,
    METADATA_WIDTH, METADATA_WIDTHS, MetadataError, MetadataIndex, MetadataRows, MetadataValueView,
    SCALAR_WIDTH, SOURCE_MAP_TABLE, ScalarError, ScalarValue, ScalarView, SourceMapIndex, Value,
    encode, index, table_byte_lengths,
};

const WIDTHS: [u32; METADATA_SCALARS_TABLE + 1] = {
    let mut widths = [4; METADATA_SCALARS_TABLE + 1];
    widths[SOURCE_MAP_TABLE] = SOURCE_MAP_WIDTH;
    widths[METADATA_TABLE] = METADATA_WIDTHS[0];
    widths[METADATA_SCALARS_TABLE] = METADATA_WIDTHS[1];
    widths
};

fn fixture(entries: &[CompiledMetadataEntry]) -> Vec<u8> {
    let source_map = [0; SOURCE_MAP_WIDTH as usize];
    let [metadata, scalars] = table_byte_lengths(entries).expect("metadata sizes");
    let mut lengths = [0; WIDTHS.len()];
    lengths[SOURCE_MAP_TABLE] = source_map.len();
    lengths[METADATA_TABLE] = metadata;
    lengths[METADATA_SCALARS_TABLE] = scalars;
    let offset = body_pool_offset(&WIDTHS, &lengths).expect("pool offset");
    let mut pool = String::new();
    let [metadata, scalars] = encode(entries, 1, &mut pool, offset).expect("encodable metadata");
    let mut tables: [&[u8]; WIDTHS.len()] = [&[]; WIDTHS.len()];
    tables[SOURCE_MAP_TABLE] = &source_map;
    tables[METADATA_TABLE] = &metadata;
    tables[METADATA_SCALARS_TABLE] = &scalars;
    write(&WIDTHS, &tables, &pool, "header").expect("encodable envelope")
}

fn entry(key: &str, value: impl Into<Value>) -> CompiledMetadataEntry {
    CompiledMetadataEntry {
        key: key.into(),
        value: value.into(),
        source_map: None,
    }
}

fn table_start(bytes: &[u8], ordinal: usize) -> usize {
    index(word(bytes, PREFIX_LEN + ENTRY_LEN * ordinal).expect("table offset")).expect("offset")
}

#[test]
fn borrows_ordered_metadata_with_repeated_keys_and_distinct_value_shapes() {
    let mut scalar = entry("語", ScalarValue::from("text"));
    scalar.source_map = Some(SourceMapIndex::new(0));
    let bytes = fixture(&[
        scalar,
        entry("語", Value::Array(vec![])),
        entry(" ", Value::Array(vec![ScalarValue::Integer(-9)])),
        entry(
            "mix",
            Value::Array(vec![ScalarValue::Boolean(false), ScalarValue::Float(1.5)]),
        ),
    ]);
    let envelope = Envelope::read(&bytes, &WIDTHS).expect("valid envelope");
    let rows =
        MetadataRows::read(&envelope, &mut envelope.body_strings.len()).expect("valid metadata");
    let first = rows.get(MetadataIndex::new(0)).expect("first row");
    assert_eq!(first.key, "語");
    assert_eq!(first.source_map, Some(SourceMapIndex::new(0)));
    let MetadataValueView::Scalar(ScalarView::String(value)) = first.value else {
        panic!("expected a string scalar");
    };
    assert_eq!(value, "text");
    assert!(ptr::eq(first.key.as_ptr(), envelope.body_strings.as_ptr()));
    assert!(ptr::eq(
        value.as_ptr(),
        envelope.body_strings["語".len()..].as_ptr()
    ));

    for (ordinal, key, expected) in [
        (1, "語", &[][..]),
        (2, " ", &[ScalarView::Integer(-9)][..]),
        (
            3,
            "mix",
            &[ScalarView::Boolean(false), ScalarView::Float(1.5)][..],
        ),
    ] {
        let row = rows.get(MetadataIndex::new(ordinal)).expect("metadata row");
        assert_eq!(row.key, key);
        assert_eq!(row.source_map, None);
        let MetadataValueView::Array(array) = row.value else {
            panic!("expected an array");
        };
        assert_eq!(array.iter().len(), expected.len());
        assert!(array.iter().eq(expected.iter().copied().map(Ok)));
    }
    assert_eq!(
        rows.get(MetadataIndex::new(4)).unwrap_err(),
        MetadataError::Table
    );

    let empty = fixture(&[]);
    let envelope = Envelope::read(&empty, &WIDTHS).expect("valid envelope");
    let rows =
        MetadataRows::read(&envelope, &mut envelope.body_strings.len()).expect("empty metadata");
    assert_eq!(
        rows.get(MetadataIndex::new(0)).unwrap_err(),
        MetadataError::Table
    );
}

#[test]
fn rejects_invalid_rows_and_noncanonical_scalar_coverage() {
    let bytes = fixture(&[
        entry("語", ScalarValue::Integer(42)),
        entry(
            "array",
            Value::Array(vec![ScalarValue::Boolean(true), ScalarValue::from("text")]),
        ),
    ]);
    let metadata = table_start(&bytes, METADATA_TABLE);
    let array = metadata + METADATA_WIDTH as usize;
    let scalars = table_start(&bytes, METADATA_SCALARS_TABLE);
    let key_offset = word(&bytes, metadata).expect("first key");
    for (at, word, error) in [
        (metadata, key_offset + 1, MetadataError::Key),
        (metadata + 4, 0, MetadataError::Key),
        (metadata + 8, 1, MetadataError::SourceMap),
        (metadata + 12, 2, MetadataError::Tag),
        (metadata + 16, 1, MetadataError::ScalarRange),
        (metadata + 20, 0, MetadataError::ScalarRange),
        (metadata + 20, 2, MetadataError::ScalarRange),
        (array + 16, 0, MetadataError::ScalarRange),
        (array + 16, 2, MetadataError::ScalarRange),
        (array + 20, 1, MetadataError::ScalarRange),
        (array + 20, 3, MetadataError::ScalarRange),
        (array + 20, u32::MAX, MetadataError::ScalarRange),
        (
            scalars + SCALAR_WIDTH as usize + 8,
            1,
            MetadataError::Scalar(ScalarError::Boolean),
        ),
    ] {
        let mut changed = bytes.clone();
        changed[at..at + 4].copy_from_slice(&word.to_le_bytes());
        let envelope = Envelope::read(&changed, &WIDTHS).expect("valid envelope");
        assert_eq!(
            MetadataRows::read(&envelope, &mut envelope.body_strings.len()).unwrap_err(),
            error,
            "word at {at}"
        );
    }
}

#[test]
fn charges_keys_and_scalar_strings_to_one_body_pool_budget() {
    let key = "語".repeat(128);
    let mut bytes = fixture(&[entry(&key, ScalarValue::from("x"))]);
    let metadata = table_start(&bytes, METADATA_TABLE);
    let scalar = table_start(&bytes, METADATA_SCALARS_TABLE);
    bytes.copy_within(metadata..metadata + 8, scalar + 4);
    let envelope = Envelope::read(&bytes, &WIDTHS).expect("valid envelope");
    assert_eq!(
        MetadataRows::read(&envelope, &mut envelope.body_strings.len()).unwrap_err(),
        MetadataError::StringBudget
    );
}

#[test]
fn writer_rejects_bad_values_and_rolls_back_body_pool() {
    let valid = entry("key", ScalarValue::from("text"));
    let mut invalid_source = entry("source", ScalarValue::Boolean(true));
    invalid_source.source_map = Some(SourceMapIndex::new(u32::MAX));
    let mut pool = String::from("prior");
    for (invalid, error) in [
        (entry("", ScalarValue::Boolean(true)), MetadataError::Key),
        (invalid_source, MetadataError::SourceMap),
        (
            entry("float", ScalarValue::Float(f64::INFINITY)),
            MetadataError::Scalar(ScalarError::Float),
        ),
    ] {
        assert_eq!(
            encode(&[valid.clone(), invalid], u32::MAX, &mut pool, 0),
            Err(error)
        );
        assert_eq!(pool, "prior");
    }
    let offset = u32::MAX - 8;
    assert_eq!(
        encode(&[valid], 0, &mut pool, offset),
        Err(MetadataError::Scalar(ScalarError::Envelope(
            EnvelopeError::Size
        )))
    );
    assert_eq!(pool, "prior");
}
