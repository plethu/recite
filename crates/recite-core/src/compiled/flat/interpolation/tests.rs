use super::super::strings::StringBudget;
use crate::ast::InterpolationType::{Boolean, Float, Integer, String as StringType};
use crate::compiled::flat::tests::encode::encode_interpolation as encode;
use crate::compiled::flat::tests::packing::body_pool_offset;
use crate::compiled::{
    CompiledChoice, CompiledChoiceEcho, CompiledDivertTarget, CompiledInterpolationBinding,
    CompiledInterpolationMode::{Current, Legacy},
    CompiledLine, MetadataIndex, MetadataRange, SourceMapIndex,
};
use crate::text::{decode_interpolation_text, is_decoded_from};

use super::super::tests::packing::{pack_group, schema_prefix};
use super::validate::decoded_matches;
use super::{
    BINDING_LEN, DESCRIPTOR_LEN, DESCRIPTOR_TABLE, Envelope, HAS_PLURAL,
    InterpolationError as Error, InterpolationRows, LEGACY, ORDINAL_TABLE, RowCounts, TextPair,
    table_byte_lengths,
};

const WIDTHS: [u32; ORDINAL_TABLE + 1] = schema_prefix();
const COUNTS: RowCounts = RowCounts {
    lines: 3,
    choices: 2,
};
const SINGULAR: &str = r"先 \{literal\} {z} {a} {z}";
const PLURAL: &str = "{both} {a}";
const PREFIX: &str = "previous scene data";

fn line(authored: &str) -> CompiledLine {
    CompiledLine {
        id: "line".try_into().unwrap(),
        source_text: decode_interpolation_text(authored),
        authored_source_text: authored.into(),
        plural_source_text: None,
        authored_plural_source_text: None,
        interpolation_bindings: vec![],
        interpolation_mode: Current,
        speaker: None,
        metadata: MetadataRange::new(MetadataIndex::new(0), 0),
        source_map: SourceMapIndex::new(0),
    }
}

fn choice(authored: &str) -> CompiledChoice {
    CompiledChoice {
        id: "choice".try_into().unwrap(),
        source_text: decode_interpolation_text(authored),
        authored_source_text: authored.into(),
        interpolation_bindings: vec![CompiledInterpolationBinding {
            name: "yes".into(),
            value: "enabled".into(),
            value_type: Boolean,
        }],
        interpolation_mode: Current,
        metadata: MetadataRange::new(MetadataIndex::new(0), 0),
        availability_requirement: None,
        availability_requirement_source_text: None,
        availability_reason_override: None,
        target: CompiledDivertTarget::End,
        echo: CompiledChoiceEcho::None,
        source_map: SourceMapIndex::new(0),
    }
}

fn fixture() -> ([CompiledLine; 3], [CompiledChoice; 2]) {
    let mut plural = line(SINGULAR);
    plural.plural_source_text = Some(PLURAL.into());
    plural.authored_plural_source_text = Some(PLURAL.into());
    plural.interpolation_bindings = [
        ("z", "name", StringType),
        ("count", "total", Integer),
        ("both", "total", Integer),
        ("a", "ratio", Float),
    ]
    .map(|(name, value, value_type)| CompiledInterpolationBinding {
        name: name.into(),
        value: value.into(),
        value_type,
    })
    .into();
    let mut legacy = line("unbalanced {");
    legacy.interpolation_mode = Legacy;
    let mut empty_plural = plural.clone();
    empty_plural.source_text = "{count}".into();
    empty_plural.authored_source_text = "{count}".into();
    empty_plural.plural_source_text = Some(String::new());
    empty_plural.authored_plural_source_text = Some(String::new());
    empty_plural.interpolation_bindings = vec![plural.interpolation_bindings[1].clone()];

    let mut legacy_choice = choice("unbalanced }");
    legacy_choice.interpolation_mode = Legacy;
    legacy_choice.interpolation_bindings.clear();
    (
        [plural, legacy, empty_plural],
        [choice("{yes}"), legacy_choice],
    )
}

fn encoded() -> ([Vec<u8>; 3], String, u32) {
    let (lines, choices) = fixture();
    let mut lengths = [0; WIDTHS.len()];
    lengths[DESCRIPTOR_TABLE..].copy_from_slice(&table_byte_lengths(&lines, &choices).unwrap());
    let offset = body_pool_offset(&WIDTHS, &lengths).unwrap();
    let mut pool = PREFIX.to_owned();
    let tables = encode(&lines, &choices, &mut pool, offset).unwrap();
    assert_eq!(tables.each_ref().map(Vec::len), lengths[DESCRIPTOR_TABLE..]);
    (tables, pool, offset)
}

fn pack(tables: &[Vec<u8>; 3], pool: &str) -> Vec<u8> {
    pack_group(&WIDTHS, DESCRIPTOR_TABLE, tables, pool)
}

#[test]
fn views_borrow_text_and_keep_binding_order_and_presence() {
    let (tables, pool, _) = encoded();
    let bytes = pack(&tables, &pool);
    let envelope = Envelope::read(&bytes, &WIDTHS).unwrap();
    let mut remaining = StringBudget::new(pool.len() - PREFIX.len());
    let rows = InterpolationRows::read(&envelope, COUNTS, &mut remaining).unwrap();
    assert_eq!(remaining.remaining(), 0);
    let plural = rows.get(0).unwrap();
    assert_eq!(plural.mode, Current);
    assert_eq!(plural.singular.decoded, "先 {literal} {z} {a} {z}");
    assert_eq!(plural.singular.authored, SINGULAR);
    assert_eq!(
        plural.plural,
        Some(TextPair {
            authored: PLURAL,
            decoded: PLURAL
        })
    );
    let bindings = plural
        .bindings
        .iter()
        .collect::<Result<Vec<_>, _>>()
        .unwrap();
    let (lines, _) = fixture();
    for (view, expected) in bindings.iter().zip(&lines[0].interpolation_bindings) {
        assert_eq!(
            (view.name, view.value, view.value_type),
            (
                expected.name.as_str(),
                expected.value.as_str(),
                expected.value_type
            )
        );
    }
    assert_eq!(bindings.len(), lines[0].interpolation_bindings.len());
    let legacy = rows.get(1).unwrap();
    assert_eq!(legacy.mode, Legacy);
    assert!(std::ptr::eq(
        legacy.singular.decoded,
        legacy.singular.authored
    ));
    assert_eq!(legacy.singular.decoded, "unbalanced {");
    assert_eq!(legacy.plural, None);
    assert_eq!(
        rows.get(2).unwrap().plural,
        Some(TextPair {
            authored: "",
            decoded: ""
        })
    );
    assert_eq!(
        rows.get(3)
            .unwrap()
            .bindings
            .iter()
            .next()
            .unwrap()
            .unwrap()
            .value_type,
        Boolean
    );
    assert_eq!(rows.get(4).unwrap().mode, Legacy);
    assert!(rows.get(5).is_none());
}

#[test]
fn streaming_decode_accepts_exactly_the_historical_forms() {
    for slashes in 0..=5 {
        for literal in ["{", "}", "[", "]", "é", "界", ""] {
            let run = "\\".repeat(slashes);
            let authored = format!("前{run}{literal}{run}後{run}");
            for candidate_slashes in 0..=slashes + 1 {
                let candidate = "\\".repeat(candidate_slashes);
                let decoded = format!("前{candidate}{literal}{run}後{run}");
                assert_eq!(
                    decoded_matches(TextPair {
                        decoded: &decoded,
                        authored: &authored
                    }),
                    is_decoded_from(&decoded, &authored),
                    "{authored:?} -> {decoded:?}"
                );
            }
        }
    }
    for (authored, decoded) in [
        (r"\\{\[\]", r"\{[]"),
        (r"\\\{\[", r"\\{\["),
        (r"\\{\[", r"\\{\["),
    ] {
        assert!(is_decoded_from(decoded, authored));
        assert!(decoded_matches(TextPair { decoded, authored }));
    }
}

#[test]
fn rejects_noncanonical_tables_and_witnesses() {
    let (tables, pool, offset) = encoded();
    for (table, at, replacement, expected) in [
        (0, 0, LEGACY | HAS_PLURAL, Error::Flags),
        (0, 0, 4, Error::Flags),
        (0, DESCRIPTOR_LEN + 12, offset, Error::Flags),
        (0, DESCRIPTOR_LEN + 20, offset, Error::Flags),
        (0, 2 * DESCRIPTOR_LEN + 36, 0, Error::Partition),
        (0, 40, u32::MAX, Error::Partition),
        (0, 4, u32::MAX, Error::Envelope(super::EnvelopeError::Size)),
        (
            0,
            4,
            offset + u32::try_from(PREFIX.len()).unwrap() + 1,
            Error::String,
        ),
        (1, 16, 4, Error::Binding),
        (1, 20, 0, Error::Witness),
        (1, 24, u32::MAX, Error::Witness),
        (
            1,
            24,
            u32::try_from(SINGULAR.rfind('z').unwrap()).unwrap(),
            Error::Witness,
        ),
        (1, BINDING_LEN + 24, 1, Error::Witness),
        (1, BINDING_LEN + 16, 0, Error::Witness),
        (1, 2 * BINDING_LEN + 20, 1, Error::Witness),
        (1, 4 * BINDING_LEN + 20, 0, Error::Witness),
        (1, 5 * BINDING_LEN + 20, 2, Error::Witness),
        (2, 0, 2, Error::Order),
        (2, 0, 4, Error::Order),
    ] {
        let mut changed = tables.clone();
        changed[table][at..at + 4].copy_from_slice(&replacement.to_le_bytes());
        let bytes = pack(&changed, &pool);
        let envelope = Envelope::read(&bytes, &WIDTHS).unwrap();
        assert_eq!(
            InterpolationRows::read(&envelope, COUNTS, &mut envelope.string_budget()).unwrap_err(),
            expected,
            "table {table}, byte {at}"
        );
    }
}

#[test]
fn a_plural_count_used_in_text_cannot_claim_to_be_unused() {
    let (mut tables, pool, _) = encoded();
    let count = &mut tables[1][4 * BINDING_LEN..5 * BINDING_LEN];
    count[20..].fill(0);
    let bytes = pack(&tables, &pool);
    let envelope = Envelope::read(&bytes, &WIDTHS).unwrap();
    assert_eq!(
        InterpolationRows::read(&envelope, COUNTS, &mut envelope.string_budget()).unwrap_err(),
        Error::Witness
    );
}

#[test]
fn rejects_wrong_row_counts_and_aliases_over_the_shared_budget() {
    let (mut tables, pool, offset) = encoded();
    let bytes = pack(&tables, &pool);
    let envelope = Envelope::read(&bytes, &WIDTHS).unwrap();
    for (counts, error) in [
        (
            RowCounts {
                lines: 3,
                choices: 1,
            },
            Error::Table,
        ),
        (
            RowCounts {
                lines: 2,
                choices: 3,
            },
            Error::Plural,
        ),
    ] {
        assert_eq!(
            InterpolationRows::read(&envelope, counts, &mut envelope.string_budget()).unwrap_err(),
            error
        );
    }

    tables[0][4..8].copy_from_slice(&offset.to_le_bytes());
    tables[0][8..12].copy_from_slice(&u32::try_from(pool.len()).unwrap().to_le_bytes());
    let bytes = pack(&tables, &pool);
    let envelope = Envelope::read(&bytes, &WIDTHS).unwrap();
    let mut remaining = StringBudget::new(pool.len() - PREFIX.len());
    assert_eq!(
        InterpolationRows::read(&envelope, COUNTS, &mut remaining).unwrap_err(),
        Error::StringBudget
    );
    assert_eq!(remaining, StringBudget::new(pool.len() - PREFIX.len()));
}

#[test]
fn writer_rejects_invalid_rows_and_rolls_back_the_pool() {
    let (lines, choices) = fixture();
    let mut pool = PREFIX.to_owned();
    let reject = |lines: &[CompiledLine], choices: &[CompiledChoice], pool: &mut String, error| {
        assert_eq!(encode(lines, choices, pool, 0).unwrap_err(), error);
        assert_eq!(pool, PREFIX);
    };

    let mut bad = lines.clone();
    bad[0].authored_plural_source_text = None;
    reject(&bad, &choices, &mut pool, Error::Plural);
    let mut bad = lines.clone();
    bad[0].interpolation_bindings[1].name = "z".into();
    reject(&bad, &choices, &mut pool, Error::Order);
    let mut bad = lines.clone();
    bad[1].authored_source_text.push('!');
    reject(&bad, &choices, &mut pool, Error::Text);
    let mut bad_choice = choices.clone();
    bad_choice[0].authored_source_text = "{missing}".into();
    reject(&lines, &bad_choice, &mut pool, Error::Binding);
    let mut bad_choice = choices;
    bad_choice[0].authored_source_text = "{yes}}".into();
    reject(&lines, &bad_choice, &mut pool, Error::Text);
}

#[test]
fn owned_and_flat_validation_reject_invalid_interpolation() {
    use super::super::{
        encode_compiled_dialogue,
        scene::{self, SceneError},
        tests::fixture::all_tables,
        text_rows::TextRowError,
    };
    use crate::compiled::CompiledDialogue;

    let ([plural, ..], [choice, ..]) = fixture();
    let mut payload = all_tables();
    let id = payload.lines[0].id.clone();
    payload.lines[0] = CompiledLine { id, ..plural };
    let id = payload.choices[0].id.clone();
    payload.choices[0] = CompiledChoice { id, ..choice };
    encode_compiled_dialogue(&CompiledDialogue::new(payload.clone())).unwrap();

    let reject = |payload, error| {
        let dialogue = CompiledDialogue::new(payload);
        assert!(encode_compiled_dialogue(&dialogue).is_err());
        assert_eq!(
            scene::encode(&dialogue),
            Err(SceneError::Text(TextRowError::Interpolation(error)))
        );
    };
    let mut bad = payload.clone();
    bad.lines[0].interpolation_bindings.remove(1);
    reject(bad, Error::Plural);
    let mut bad = payload.clone();
    bad.lines[0].interpolation_bindings[0].value = "bad value".into();
    reject(bad, Error::Binding);
    let mut bad = payload.clone();
    bad.lines[0].interpolation_bindings[1].name = "unused".into();
    reject(bad, Error::Witness);
    payload.choices[0].source_text = "different".into();
    reject(payload, Error::Text);
}
