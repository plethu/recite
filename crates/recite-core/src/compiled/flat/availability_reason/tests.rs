use std::ptr;

use crate::ScalarValue;
use crate::compiled::{
    CompiledAvailabilityReason as Reason, CompiledAvailabilityReasonArgBinding as Binding,
    CompiledAvailabilityReasonArgValue as Value, CompiledConditionAvailabilityReason as Mapping,
};
use crate::text::{PlaceholderSyntaxKind, extract_placeholder_names, placeholder_names_where};

use super::super::{ENTRY_LEN, PREFIX_LEN, body_pool_offset, write};
use super::{
    AVAILABILITY_REASON_WIDTHS, AvailabilityReasonError as Error, AvailabilityReasons,
    BINDING_TABLE, BINDING_WIDTH, BindingView, Envelope, EnvelopeError, LookupError,
    MAPPING_LOOKUP_TABLE, MAPPING_TABLE, REASON_LOOKUP_TABLE, REASON_TABLE, ReasonValueView,
    ReasonView, ScalarError, ScalarView, encode, has_placeholder_shape, index, table_byte_lengths,
    word,
};

const WIDTHS: [u32; MAPPING_LOOKUP_TABLE + 1] = {
    let mut widths = [4; MAPPING_LOOKUP_TABLE + 1];
    let mut i = 0;
    while i < AVAILABILITY_REASON_WIDTHS.len() {
        widths[REASON_TABLE + i] = AVAILABILITY_REASON_WIDTHS[i];
        i += 1;
    }
    widths
};

const TEMPLATE: &str = r"先 \{literal\} \[目\] {café} / {café}";

fn reason(id: &str, template: &str) -> Reason {
    Reason {
        id: id.try_into().unwrap(),
        template: template.into(),
    }
}

fn mapping(function: &str, id: &str, bindings: Vec<Binding>) -> Mapping {
    Mapping {
        function: function.into(),
        reason: id.try_into().unwrap(),
        args: bindings,
    }
}

fn binding(name: &str, value: Value) -> Binding {
    Binding {
        name: name.into(),
        value,
    }
}

fn data() -> ([Reason; 2], [Mapping; 2]) {
    (
        [reason("鍵", TEMPLATE), reason("  a  ", "")],
        [
            mapping(
                "条件 ?!",
                "  a  ",
                vec![
                    binding("  ", Value::ConditionArg(u32::MAX)),
                    binding("名 ?", Value::Literal(ScalarValue::from("値"))),
                    binding("名 ?", Value::Literal(ScalarValue::Integer(i64::MIN))),
                    binding("bool", Value::Literal(ScalarValue::Boolean(true))),
                    binding("float", Value::Literal(ScalarValue::Float(-0.0))),
                ],
            ),
            mapping(" ", "鍵", vec![]),
        ],
    )
}

fn pack(tables: &[Vec<u8>; 5], pool: &str) -> Vec<u8> {
    let mut rows: [&[u8]; WIDTHS.len()] = [&[]; WIDTHS.len()];
    for (target, table) in rows[REASON_TABLE..].iter_mut().zip(tables) {
        *target = table;
    }
    write(&WIDTHS, &rows, pool, "header").unwrap()
}

fn encode_fixture(reasons: &[Reason], mappings: &[Mapping]) -> ([Vec<u8>; 5], String, u32) {
    let mut lengths = [0; WIDTHS.len()];
    lengths[REASON_TABLE..].copy_from_slice(&table_byte_lengths(reasons, mappings).unwrap());
    let offset = body_pool_offset(&WIDTHS, &lengths).unwrap();
    let mut pool = String::new();
    let tables = encode(reasons, mappings, &mut pool, offset).unwrap();
    assert_eq!(tables.each_ref().map(Vec::len), lengths[REASON_TABLE..]);
    (tables, pool, offset)
}

fn fixture() -> Vec<u8> {
    let (reasons, mappings) = data();
    let (tables, pool, _) = encode_fixture(&reasons, &mappings);
    pack(&tables, &pool)
}

fn set_word(bytes: &mut [u8], table: usize, offset: usize, value: u32) {
    let start = index(word(bytes, PREFIX_LEN + ENTRY_LEN * table).unwrap()).unwrap() + offset;
    bytes[start..start + 4].copy_from_slice(&value.to_le_bytes());
}

fn read_error(bytes: &[u8]) -> Error {
    {
        let envelope = &Envelope::read(bytes, &WIDTHS).unwrap();
        AvailabilityReasons::read(envelope, &mut envelope.body_strings.len())
    }
    .unwrap_err()
}

#[test]
fn borrows_reasons_and_ordered_bindings_in_input_order() {
    let bytes = fixture();
    let envelope = Envelope::read(&bytes, &WIDTHS).unwrap();
    let view = AvailabilityReasons::read(&envelope, &mut envelope.body_strings.len()).unwrap();
    let first = view.get_reason(0).unwrap();
    assert_eq!(
        first,
        ReasonView {
            id: "鍵",
            template: TEMPLATE
        }
    );
    assert_eq!(view.find_reason("鍵"), Some(first));
    assert_eq!(
        view.get_reason(1),
        Some(ReasonView {
            id: "  a  ",
            template: ""
        })
    );
    assert_eq!(view.find_reason("  a  "), view.get_reason(1));
    assert_eq!(view.find_reason("a"), None);
    assert_eq!(view.get_reason(2), None);

    let first = view.get_mapping(0).unwrap();
    assert_eq!((first.function, first.reason), ("条件 ?!", "  a  "));
    assert_eq!(
        view.find_mapping("条件 ?!").unwrap().function,
        first.function
    );
    let bindings: Vec<_> = first.args.iter().collect::<Result<_, _>>().unwrap();
    let expected = [
        ("  ", ReasonValueView::ConditionArg(u32::MAX)),
        ("名 ?", ReasonValueView::Literal(ScalarView::String("値"))),
        (
            "名 ?",
            ReasonValueView::Literal(ScalarView::Integer(i64::MIN)),
        ),
        ("bool", ReasonValueView::Literal(ScalarView::Boolean(true))),
        ("float", ReasonValueView::Literal(ScalarView::Float(-0.0))),
    ]
    .map(|(name, value)| BindingView { name, value });
    assert_eq!(bindings, expected);
    let ReasonValueView::Literal(ScalarView::Float(value)) = bindings[4].value else {
        panic!("expected a float");
    };
    assert!(value.is_sign_negative());
    let ReasonValueView::Literal(ScalarView::String(value)) = bindings[1].value else {
        panic!("expected a string");
    };
    for borrowed in [
        view.get_reason(0).unwrap().template,
        first.function,
        first.reason,
        bindings[1].name,
        value,
    ] {
        let start = envelope.body_strings.as_ptr() as usize;
        let pointer = borrowed.as_ptr() as usize;
        assert!((start..start + envelope.body_strings.len()).contains(&pointer));
    }
    assert!(ptr::eq(first.reason, view.get_reason(1).unwrap().id));

    let second = view.find_mapping(" ").unwrap();
    assert_eq!(
        (second.function, second.reason, second.args.iter().len()),
        (" ", "鍵", 0)
    );
    assert_eq!(view.get_mapping(1).unwrap().function, second.function);
    assert!(view.get_mapping(2).is_none());
    assert!(view.find_mapping("missing").is_none());
}

#[test]
fn accepts_empty_tables() {
    let (tables, pool, _) = encode_fixture(&[], &[]);
    let bytes = pack(&tables, &pool);
    let envelope = Envelope::read(&bytes, &WIDTHS).unwrap();
    let view = AvailabilityReasons::read(&envelope, &mut envelope.body_strings.len()).unwrap();
    assert!(view.get_reason(0).is_none());
    assert!(view.get_mapping(0).is_none());
    assert!(view.find_reason("").is_none());
    assert!(view.find_mapping("").is_none());
}

#[test]
fn template_reader_matches_messagepack_placeholder_rule() {
    for (template, valid) in [
        ("", true),
        (TEMPLATE, true),
        ("{字.値}", false),
        ("{🌿}", true),
        (r"\{unfinished", true),
        ("{", false),
        ("bad }", false),
        ("{}", false),
        ("{has space}", false),
        ("{{nested}}", false),
    ] {
        assert_eq!(
            placeholder_names_where(template, has_placeholder_shape).is_ok(),
            valid,
            "{template:?}"
        );
        let (tables, mut pool, _) =
            encode_fixture(&[reason("key", &"x".repeat(template.len()))], &[]);
        pool.replace_range(3..3 + template.len(), template);
        let bytes = pack(&tables, &pool);
        let envelope = Envelope::read(&bytes, &WIDTHS).unwrap();
        let decoded = AvailabilityReasons::read(&envelope, &mut envelope.body_strings.len())
            .map(|view| view.get_reason(0).unwrap().template);
        assert_eq!(
            decoded,
            if valid {
                Ok(template)
            } else {
                Err(Error::Template)
            }
        );
    }

    let error = extract_placeholder_names("字 {bad name}").unwrap_err();
    assert_eq!(
        error.kind(),
        &PlaceholderSyntaxKind::InvalidName("bad name".into())
    );
    assert_eq!(error.message(), "invalid placeholder name 'bad name'");
    assert_eq!(error.range(), 5..13);
}

#[test]
fn rejects_malformed_references_tags_and_ranges() {
    let bytes = fixture();
    let pool_offset = Envelope::read(&bytes, &WIDTHS).unwrap().pool_offset;
    let binding_width = BINDING_WIDTH as usize;
    for (table, offset, value, expected) in [
        (REASON_TABLE, 0, pool_offset + 1, Error::Id),
        (REASON_TABLE, 8, pool_offset - 1, Error::Template),
        (MAPPING_TABLE, 4, 0, Error::Function),
        (MAPPING_TABLE, 8, 2, Error::ReasonReference),
        (MAPPING_TABLE, 12, 1, Error::ArgumentRange),
        (MAPPING_TABLE, 16, 6, Error::ArgumentRange),
        (MAPPING_TABLE, 32, 4, Error::ArgumentRange),
        (MAPPING_TABLE, 36, u32::MAX, Error::ArgumentRange),
        (BINDING_TABLE, 4, 0, Error::ArgumentName),
        (BINDING_TABLE, 8, 5, Error::Scalar(ScalarError::Tag)),
        (BINDING_TABLE, 16, 1, Error::ConditionArg),
        (
            BINDING_TABLE,
            binding_width + 12,
            pool_offset - 1,
            Error::Scalar(ScalarError::String),
        ),
        (
            BINDING_TABLE,
            3 * binding_width + 16,
            1,
            Error::Scalar(ScalarError::Boolean),
        ),
        (
            BINDING_TABLE,
            4 * binding_width + 16,
            0x7ff0_0000,
            Error::Scalar(ScalarError::Float),
        ),
    ] {
        let mut corrupt = bytes.clone();
        set_word(&mut corrupt, table, offset, value);
        assert_eq!(
            read_error(&corrupt),
            expected,
            "table {table}, offset {offset}"
        );
    }

    let mut trailing_binding = bytes;
    set_word(&mut trailing_binding, MAPPING_TABLE, 16, 4);
    set_word(&mut trailing_binding, MAPPING_TABLE, 32, 4);
    assert_eq!(read_error(&trailing_binding), Error::ArgumentRange);
}

#[test]
fn rejects_blank_id_and_bad_indexes() {
    let (reasons, mappings) = data();
    let (tables, mut pool, _) = encode_fixture(&reasons, &mappings);
    pool.replace_range(..3, "\u{3000}");
    assert_eq!(read_error(&pack(&tables, &pool)), Error::Id);

    for table in [REASON_LOOKUP_TABLE, MAPPING_LOOKUP_TABLE] {
        let (tables, mut pool, _) = encode_fixture(&reasons, &mappings);
        // Leave room in the shared budget even when a duplicate refers to a longer key.
        pool.push_str("padding");
        let bytes = pack(&tables, &pool);
        let mut corrupt = bytes.clone();
        for (offset, error) in [(0, LookupError::TargetId), (2, LookupError::TargetIndex)] {
            set_word(&mut corrupt, table, 8, offset);
            assert_eq!(read_error(&corrupt), Error::Lookup(error));
        }
        let start = index(word(&bytes, PREFIX_LEN + ENTRY_LEN * table).unwrap()).unwrap();
        corrupt.clone_from(&bytes);
        corrupt.copy_within(start..start + 12, start + 12);
        assert_eq!(read_error(&corrupt), Error::Lookup(LookupError::Order));

        let mut lengths = [0; WIDTHS.len()];
        lengths[REASON_TABLE..].copy_from_slice(&tables.each_ref().map(Vec::len));
        lengths[table] = 12;
        let offset = body_pool_offset(&WIDTHS, &lengths).unwrap();
        let mut pool = String::new();
        let mut tables = encode(&reasons, &mappings, &mut pool, offset).unwrap();
        tables[table - REASON_TABLE].truncate(12);
        assert_eq!(
            read_error(&pack(&tables, &pool)),
            Error::Lookup(LookupError::RowCount)
        );
    }
}

#[test]
fn charges_all_string_references_before_scanning_templates() {
    let (tables, mut pool, offset) = encode_fixture(
        &[reason("key", "plain")],
        &[mapping("check", "key", vec![])],
    );
    pool.replace_range(3..8, "}lain");
    let bytes = pack(&tables, &pool);
    assert_eq!(read_error(&bytes), Error::Template);

    let mut corrupt = bytes.clone();
    set_word(&mut corrupt, REASON_TABLE, 8, offset);
    set_word(
        &mut corrupt,
        REASON_TABLE,
        12,
        pool.len().try_into().unwrap(),
    );
    assert_eq!(read_error(&corrupt), Error::StringBudget);

    let mut corrupt = bytes;
    set_word(&mut corrupt, MAPPING_LOOKUP_TABLE, 0, offset);
    set_word(&mut corrupt, MAPPING_LOOKUP_TABLE, 4, 6);
    assert_eq!(read_error(&corrupt), Error::Lookup(LookupError::String));
}

#[test]
fn rolls_pool_back_on_semantic_and_size_errors() {
    let (reasons, mappings) = data();
    let mut pool = String::from("earlier tables");
    let mut bad_mappings = mappings.clone();
    for (bad, expected) in [
        (
            mapping("missing", "unknown", vec![]),
            Error::ReasonReference,
        ),
        (mapping("", "鍵", vec![]), Error::Function),
        (
            mapping("name", "鍵", vec![binding("", Value::ConditionArg(0))]),
            Error::ArgumentName,
        ),
        (
            mapping(
                "finite",
                "鍵",
                vec![binding(
                    "name",
                    Value::Literal(ScalarValue::Float(f64::NAN)),
                )],
            ),
            Error::Scalar(ScalarError::Float),
        ),
        (mappings[0].clone(), Error::Function),
    ] {
        bad_mappings[1] = bad;
        assert_eq!(
            encode(&reasons, &bad_mappings, &mut pool, 10),
            Err(expected)
        );
        assert_eq!(pool, "earlier tables");
    }

    for (bad, expected) in [
        (reason("broken", "}"), Error::Template),
        (reasons[0].clone(), Error::Id),
    ] {
        assert_eq!(
            encode(&[reasons[0].clone(), bad], &[], &mut pool, 10),
            Err(expected)
        );
        assert_eq!(pool, "earlier tables");
    }

    let one = [reason("id", "")];
    assert_eq!(
        encode(&one, &[], &mut pool, u32::MAX - 17),
        Err(Error::Envelope(EnvelopeError::Size))
    );
    assert_eq!(pool, "earlier tables");
}
