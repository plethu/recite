use std::ptr;

use crate::EffectId;
use crate::ScalarValue;
use crate::compiled::CompiledArgument;

use super::super::argument::ArgumentView;
use super::super::metadata::{METADATA_TABLE, METADATA_WIDTHS};
use super::super::scalar::{ScalarError, ScalarView};
use super::super::source_map::SOURCE_MAP_WIDTH;
use super::super::{ENTRY_LEN, PREFIX_LEN, body_pool_offset, write};
use super::{
    ArgumentError, CompiledEffect, EFFECT_ARGUMENT_TABLE, EFFECT_ID_INDEX_TABLE, EFFECT_TABLE,
    EFFECT_WIDTH, EFFECT_WIDTHS, EffectError, EffectIndex, EffectMode, Effects, Envelope,
    EnvelopeError, SOURCE_MAP_TABLE, SourceMapIndex, encode, index, table_byte_lengths, word,
};

const WIDTHS: [u32; EFFECT_ID_INDEX_TABLE + 1] = {
    let mut widths = [4; EFFECT_ID_INDEX_TABLE + 1];
    widths[SOURCE_MAP_TABLE] = SOURCE_MAP_WIDTH;
    widths[METADATA_TABLE] = METADATA_WIDTHS[0];
    widths[METADATA_TABLE + 1] = METADATA_WIDTHS[1];
    widths[EFFECT_TABLE] = EFFECT_WIDTHS[0];
    widths[EFFECT_ARGUMENT_TABLE] = EFFECT_WIDTHS[1];
    widths[EFFECT_ID_INDEX_TABLE] = EFFECT_WIDTHS[2];
    widths
};

fn effect(id: &str, mode: EffectMode, args: Vec<CompiledArgument>) -> CompiledEffect {
    CompiledEffect {
        id: EffectId::new(id).expect("valid id"),
        mode,
        function: "演出.play".into(),
        args,
        source_map: SourceMapIndex::new(1),
    }
}

fn fixture(effects: &[CompiledEffect]) -> Vec<u8> {
    let source_map = [0; 2 * SOURCE_MAP_WIDTH as usize];
    let [rows, args, sorted] = table_byte_lengths(effects).expect("table sizes");
    let mut lengths = [0; WIDTHS.len()];
    lengths[SOURCE_MAP_TABLE] = source_map.len();
    lengths[EFFECT_TABLE] = rows;
    lengths[EFFECT_ARGUMENT_TABLE] = args;
    lengths[EFFECT_ID_INDEX_TABLE] = sorted;
    let offset = body_pool_offset(&WIDTHS, &lengths).expect("pool offset");
    let mut pool = String::new();
    let [rows, args, sorted] = encode(effects, 2, &mut pool, offset).expect("encodable effects");
    let mut tables: [&[u8]; WIDTHS.len()] = [&[]; WIDTHS.len()];
    tables[SOURCE_MAP_TABLE] = &source_map;
    tables[EFFECT_TABLE] = &rows;
    tables[EFFECT_ARGUMENT_TABLE] = &args;
    tables[EFFECT_ID_INDEX_TABLE] = &sorted;
    write(&WIDTHS, &tables, &pool, "header").expect("encodable envelope")
}

fn table_start(bytes: &[u8], ordinal: usize) -> usize {
    index(word(bytes, PREFIX_LEN + ENTRY_LEN * ordinal).expect("table offset")).expect("offset")
}

fn set_word(bytes: &mut [u8], table: usize, offset: usize, value: u32) {
    let start = table_start(bytes, table) + offset;
    bytes[start..start + 4].copy_from_slice(&value.to_le_bytes());
}

fn read_error(bytes: &[u8]) -> EffectError {
    {
        let envelope = &Envelope::read(bytes, &WIDTHS).expect("valid envelope");
        Effects::read(envelope, &mut envelope.body_strings.len())
    }
    .unwrap_err()
}

#[test]
fn reads_source_order_and_borrows_every_argument_type() {
    let bytes = fixture(&[
        effect(
            "終",
            EffectMode::Blocking,
            vec![
                CompiledArgument::Identifier("Cafe\u{301}".into()),
                CompiledArgument::Value(ScalarValue::from("Cafe\u{301}")),
                CompiledArgument::Value(ScalarValue::Integer(i64::MIN)),
                CompiledArgument::Value(ScalarValue::Float(-0.0)),
                CompiledArgument::Value(ScalarValue::Boolean(true)),
            ],
        ),
        effect("a id", EffectMode::Deferred, vec![]),
        effect(
            "Å",
            EffectMode::Immediate,
            vec![CompiledArgument::Identifier("変数".into())],
        ),
    ]);
    let envelope = Envelope::read(&bytes, &WIDTHS).expect("valid envelope");
    let effects =
        Effects::read(&envelope, &mut envelope.body_strings.len()).expect("valid effects");
    assert_eq!(effects.len(), 3);
    let first = effects.get(EffectIndex::new(0)).expect("first effect");
    assert_eq!(
        (first.id, first.mode, first.function),
        ("終", EffectMode::Blocking, "演出.play")
    );
    assert_eq!(first.source_map, SourceMapIndex::new(1));
    assert!(ptr::eq(first.id.as_ptr(), envelope.body_strings.as_ptr()));
    let args = first
        .args
        .iter()
        .collect::<Result<Vec<_>, _>>()
        .expect("checked args");
    assert_eq!(
        args,
        [
            ArgumentView::Identifier("Cafe\u{301}"),
            ArgumentView::Value(ScalarView::String("Cafe\u{301}")),
            ArgumentView::Value(ScalarView::Integer(i64::MIN)),
            ArgumentView::Value(ScalarView::Float(-0.0)),
            ArgumentView::Value(ScalarView::Boolean(true)),
        ]
    );
    let ArgumentView::Value(ScalarView::Float(value)) = args[3] else {
        panic!("expected float")
    };
    assert!(value.is_sign_negative());
    let second = effects.get(EffectIndex::new(1)).expect("second effect");
    assert_eq!(
        (second.id, second.mode, second.args.iter().len()),
        ("a id", EffectMode::Deferred, 0)
    );
    let third = effects.get(EffectIndex::new(2)).expect("third effect");
    assert_eq!((third.id, third.mode), ("Å", EffectMode::Immediate));
    assert!(third.args.iter().eq([Ok(ArgumentView::Identifier("変数"))]));
    assert_eq!(
        effects.get(EffectIndex::new(3)).unwrap_err(),
        EffectError::Table
    );

    let sorted = envelope.table(EFFECT_ID_INDEX_TABLE).expect("ID table");
    assert_eq!(
        sorted.rows,
        [1u32, 2, 0].map(u32::to_le_bytes).as_flattened()
    );
}

#[test]
fn accepts_empty_tables() {
    let bytes = fixture(&[]);
    let envelope = Envelope::read(&bytes, &WIDTHS).expect("valid envelope");
    assert_eq!(
        Effects::read(&envelope, &mut envelope.body_strings.len())
            .expect("valid effects")
            .len(),
        0
    );
}

#[test]
fn rejects_noncanonical_argument_ranges() {
    let original = fixture(&[
        effect(
            "one",
            EffectMode::Deferred,
            vec![CompiledArgument::Identifier("arg".into())],
        ),
        effect(
            "two",
            EffectMode::Deferred,
            vec![CompiledArgument::Identifier("arg".into())],
        ),
    ]);
    let second = EFFECT_WIDTH as usize;
    for (offset, value) in [
        (20, 1),
        (24, 0),
        (second + 20, 0),
        (second + 24, 0),
        (second + 24, u32::MAX),
        (24, 3),
    ] {
        let mut bytes = original.clone();
        set_word(&mut bytes, EFFECT_TABLE, offset, value);
        assert_eq!(
            read_error(&bytes),
            EffectError::ArgumentRange,
            "offset {offset}, value {value}"
        );
    }
}

#[test]
fn rejects_invalid_fields_and_sorted_ordinals() {
    let original = fixture(&[
        effect("z", EffectMode::Immediate, vec![]),
        effect("a", EffectMode::Blocking, vec![]),
    ]);
    for (table, offset, value, expected) in [
        (EFFECT_TABLE, 8, 3, EffectError::Mode),
        (EFFECT_TABLE, 28, 2, EffectError::SourceMap),
        (EFFECT_TABLE, 4, 0, EffectError::Id),
        (EFFECT_TABLE, 0, u32::MAX, EffectError::Id),
        (EFFECT_TABLE, 16, 1, EffectError::Function),
        (EFFECT_ID_INDEX_TABLE, 0, 0, EffectError::Index),
        (EFFECT_ID_INDEX_TABLE, 4, 1, EffectError::Index),
        (EFFECT_ID_INDEX_TABLE, 4, u32::MAX, EffectError::Index),
    ] {
        let mut bytes = original.clone();
        set_word(&mut bytes, table, offset, value);
        assert_eq!(read_error(&bytes), expected);
    }

    let mut reversed = original.clone();
    set_word(&mut reversed, EFFECT_ID_INDEX_TABLE, 0, 0);
    set_word(&mut reversed, EFFECT_ID_INDEX_TABLE, 4, 1);
    assert_eq!(read_error(&reversed), EffectError::Index);

    let mut duplicate_id = original;
    let pool_offset = index(word(&duplicate_id, 20).expect("pool offset")).expect("offset");
    duplicate_id[pool_offset] = b'a';
    assert_eq!(read_error(&duplicate_id), EffectError::Index);
    duplicate_id[pool_offset] = b' ';
    assert_eq!(read_error(&duplicate_id), EffectError::Id);
}

#[test]
fn charges_argument_and_effect_strings_before_checking_id_order() {
    let long = "z".repeat(4096);
    let mut bytes = fixture(&[
        effect(
            "a",
            EffectMode::Immediate,
            vec![CompiledArgument::Value(ScalarValue::from(long.as_str()))],
        ),
        effect("z", EffectMode::Blocking, vec![]),
    ]);
    let arg = table_start(&bytes, EFFECT_ARGUMENT_TABLE);
    let offset = word(&bytes, arg + 4).expect("string offset");
    let len = word(&bytes, arg + 8).expect("string length");
    set_word(&mut bytes, EFFECT_TABLE, 0, offset);
    set_word(&mut bytes, EFFECT_TABLE, 4, len);
    assert_eq!(read_error(&bytes), EffectError::StringBudget);
}

#[test]
fn rolls_back_pool_on_late_write_errors() {
    let first = effect("first", EffectMode::Deferred, vec![]);
    let second = |args| effect("second", EffectMode::Immediate, args);
    let mut bad_function = second(vec![]);
    bad_function.function = "two words".into();
    let mut bad_source = second(vec![]);
    bad_source.source_map = SourceMapIndex::new(2);
    for (last, expected) in [
        (bad_function, EffectError::Function),
        (bad_source, EffectError::SourceMap),
        (
            second(vec![CompiledArgument::Identifier("1bad".into())]),
            EffectError::Argument(ArgumentError::Identifier),
        ),
        (
            second(vec![CompiledArgument::Value(ScalarValue::Float(
                f64::INFINITY,
            ))]),
            EffectError::Argument(ArgumentError::Scalar(ScalarError::Float)),
        ),
        (first.clone(), EffectError::Id),
    ] {
        let mut pool = String::from("prefix");
        assert_eq!(
            encode(&[first.clone(), last], 2, &mut pool, 0),
            Err(expected)
        );
        assert_eq!(pool, "prefix");
    }
    let mut pool = String::from("prefix");
    assert_eq!(
        encode(&[first], 2, &mut pool, u32::MAX - 11),
        Err(EffectError::Envelope(EnvelopeError::Size)),
    );
    assert_eq!(pool, "prefix");
}
