use super::super::tests::fixture::{call, text_payload};
use super::super::tests::packing::{set_table_word as set, table_start};
use crate::compiled::flat::tests::encode::encode_text_rows as encode;
use crate::compiled::{
    ChoiceIndex, ChoiceLookupTable, CompiledChoiceEcho, CompiledConditionExpression,
    CompiledDialogue, CompiledInterpolationBinding, LineIndex, SpeakerIndex,
    decode_compiled_dialogue_messagepack, encode_compiled_dialogue_messagepack,
};

use crate::AvailabilityReasonId;

use super::super::condition::{NodeView, Root, RootView};
use super::super::interpolation::{InterpolationView, TextPair};
use super::super::lookup::LOOKUP_WIDTH;
use super::super::{index, metadata, source_map, word};
use super::{TextRowError as Error, *};

mod fixture;

use fixture::{COUNTS, WIDTHS};

const CHOICE_WIDTH: usize = TEXT_ROW_WIDTHS[1] as usize;

fn with_rows<'a, T>(
    bytes: &'a [u8],
    remaining: &mut StringBudget,
    inspect: impl FnOnce(LineChoiceRows<'a>, &Conditions<'a>, &Envelope<'a>) -> T,
) -> Result<T> {
    let envelope = Envelope::read(bytes, &WIDTHS).unwrap();
    let conditions = Conditions::read(&envelope, &mut envelope.string_budget()).unwrap();
    let reasons = AvailabilityReasons::read(&envelope, &mut envelope.string_budget()).unwrap();
    let rows = LineChoiceRows::read(&envelope, COUNTS, &conditions, &reasons, remaining)?;
    Ok(inspect(rows, &conditions, &envelope))
}

fn assert_rejected(bytes: &[u8], budget: usize, expected: Error) {
    let mut remaining = StringBudget::new(budget);
    assert_eq!(
        with_rows(bytes, &mut remaining, |_, _, _| ()),
        Err(expected)
    );
    assert_eq!(remaining, StringBudget::new(budget));
}

fn assert_interpolation(
    view: &InterpolationView<'_>,
    singular: TextPair<'_>,
    plural: Option<TextPair<'_>>,
    bindings: &[CompiledInterpolationBinding],
) {
    assert_eq!(view.singular, singular);
    assert_eq!(view.plural, plural);
    assert_eq!(view.bindings.iter().len(), bindings.len());
    for (actual, expected) in view.bindings.iter().zip(bindings) {
        let actual = actual.unwrap();
        assert_eq!(actual.name, expected.name);
        assert_eq!(actual.value, expected.value);
        assert_eq!(actual.value_type, expected.value_type);
    }
}

#[test]
fn borrows_v0_fields_in_source_order_and_preserves_later_roots() {
    let original = CompiledDialogue::new(text_payload());
    let v0 = encode_compiled_dialogue_messagepack(&original).unwrap();
    let owned = decode_compiled_dialogue_messagepack(&v0).unwrap();
    assert_eq!(owned.lines, original.lines);
    assert_eq!(owned.choices, original.choices);
    let (bytes, remaining) = fixture::encode(&owned);
    let mut remaining = StringBudget::new(remaining);
    assert_eq!(fixture::encode(&original).0, bytes);

    with_rows(&bytes, &mut remaining, |rows, conditions, envelope| {
        assert_eq!((LINE_TABLE, CHOICE_TABLE), (28, 29));
        assert_eq!(rows.counts().lines, 2);
        assert_eq!(rows.counts().choices, 3);
        assert!(rows.line(LineIndex::new(2)).is_none());
        assert!(rows.choice(ChoiceIndex::new(3)).is_none());
        assert_eq!(rows.consumed_roots(), 2);
        assert_eq!(conditions.len(), 3);
        let RootView::DirectCall(trailing) = conditions.root(rows.consumed_roots()).unwrap() else {
            panic!("expected the statement root");
        };
        assert_eq!(conditions.call(trailing).unwrap().function, "statement");

        let spans = source_map::SourceMap::read(envelope, &mut envelope.string_budget()).unwrap();
        let metadata =
            metadata::MetadataRows::read(envelope, &mut envelope.string_budget()).unwrap();
        for (ordinal, line) in (0..).zip(&owned.lines) {
            let view = rows.line(LineIndex::new(ordinal)).unwrap();
            assert_eq!(view.id, line.id.as_str());
            assert_eq!(view.speaker, line.speaker);
            assert_eq!(view.metadata, line.metadata);
            assert_eq!(view.source_map, line.source_map);
            assert_eq!(view.interpolation.mode, line.interpolation_mode);
            assert_interpolation(
                &view.interpolation,
                TextPair {
                    decoded: &line.source_text,
                    authored: &line.authored_source_text,
                },
                line.plural_source_text
                    .as_deref()
                    .zip(line.authored_plural_source_text.as_deref())
                    .map(|(decoded, authored)| TextPair { decoded, authored }),
                &line.interpolation_bindings,
            );
            assert_eq!(rows.line_lookup().find(view.id), Some(ordinal));
            let row = envelope.table(LINE_TABLE).unwrap().row(ordinal).unwrap();
            let borrowed_id = envelope
                .body_pool()
                .get(word(row, 0).unwrap(), word(row, 4).unwrap())
                .unwrap();
            assert!(std::ptr::eq(view.id, borrowed_id));
            let span = spans.get(view.source_map).unwrap();
            let expected = &owned.source_maps[view.source_map.as_u32() as usize].span;
            assert_eq!(
                (span.file, span.start, span.end),
                (expected.file.as_str(), expected.start, expected.end)
            );
        }
        assert_eq!(
            metadata
                .get(rows.line(LineIndex::new(0)).unwrap().metadata.start)
                .unwrap()
                .key,
            "scene"
        );
        assert_eq!(rows.line_lookup().entry(0).unwrap(), ("  a  ", 1));
        assert_eq!(rows.choice_lookup().entry(0).unwrap(), ("b", 1));
        assert_eq!(rows.line_lookup().find("a"), None);

        for (ordinal, choice) in (0..).zip(&owned.choices) {
            let view = rows.choice(ChoiceIndex::new(ordinal)).unwrap();
            assert_eq!(rows.choice_lookup().find(view.id), Some(ordinal));
            assert_eq!(view.id, choice.id.as_str());
            assert_eq!(view.metadata, choice.metadata);
            assert_eq!(view.source_map, choice.source_map);
            assert_eq!(view.target, choice.target);
            assert_eq!(
                view.echo,
                match &choice.echo {
                    CompiledChoiceEcho::None => EchoView::None,
                    CompiledChoiceEcho::SelectedText => EchoView::SelectedText,
                    CompiledChoiceEcho::ExplicitLine(id) => EchoView::ExplicitLine(id.as_str()),
                }
            );
            assert_eq!(
                view.availability_requirement_source_text,
                choice.availability_requirement_source_text.as_deref()
            );
            assert_eq!(
                view.availability_reason_override,
                choice
                    .availability_reason_override
                    .as_ref()
                    .map(AvailabilityReasonId::as_str)
            );
            assert_eq!(view.interpolation.mode, choice.interpolation_mode);
            assert_interpolation(
                &view.interpolation,
                TextPair {
                    decoded: &choice.source_text,
                    authored: &choice.authored_source_text,
                },
                None,
                &choice.interpolation_bindings,
            );
            match (
                view.availability_requirement,
                &choice.availability_requirement,
            ) {
                (Some(root), Some(CompiledConditionExpression::Call(expected))) => {
                    let RootView::Expression(node) = conditions.root(root).unwrap() else {
                        panic!("expected expression");
                    };
                    let NodeView::Call(call) = conditions.node(node).unwrap() else {
                        panic!("expected call");
                    };
                    assert_eq!(conditions.call(call).unwrap().function, expected.function);
                }
                (None, None) => {}
                _ => panic!("availability requirement changed"),
            }
        }
    })
    .unwrap();
    assert_eq!(remaining.remaining(), 0);
}

#[test]
fn optional_fields_use_independent_presence_and_zero_unused_words() {
    let mut payload = text_payload();
    payload.choices[2].availability_reason_override = Some("missing".try_into().unwrap());
    let (bytes, budget) = fixture::encode(&CompiledDialogue::new(payload));
    let mut budget = StringBudget::new(budget);
    with_rows(&bytes, &mut budget, |rows, _, envelope| {
        let table = envelope.table(CHOICE_TABLE).unwrap();
        let first = table.row(0).unwrap();
        let second = table.row(1).unwrap();
        let third = table.row(2).unwrap();
        assert_eq!(word(first, 24), Some(1));
        assert_ne!(word(first, 28), Some(0));
        assert_eq!(&first[32..44], &[0; 12]);
        assert_eq!(word(second, 20), Some(u32::MAX));
        assert_eq!(word(second, 24), Some(3));
        assert_eq!(&second[44..52], &[0; 8]);
        assert_eq!(&second[56..64], &[0; 8]);
        assert_eq!(word(third, 24), Some(2));
        assert_eq!(&third[28..36], &[0; 8]);
        assert_eq!(&third[52..64], &[0; 12]);
        assert_eq!(
            rows.choice(ChoiceIndex::new(0))
                .unwrap()
                .availability_requirement_source_text,
            Some("")
        );
        assert_eq!(
            rows.choice(ChoiceIndex::new(2))
                .unwrap()
                .availability_requirement_source_text,
            None
        );
    })
    .unwrap();
    assert_eq!(budget.remaining(), 0);
}

#[test]
fn rejects_malformed_words_and_lookup_targets() {
    let (bytes, budget) = fixture::encode(&CompiledDialogue::new(text_payload()));
    for (table, field, value, error) in [
        (LINE_TABLE, 0, 0, Error::String),
        (LINE_TABLE, 0, u32::MAX, Error::String),
        (LINE_TABLE, 4, 1, Error::String), // Split the UTF-8 encoding of the first ID.
        (LINE_TABLE, 4, 0, Error::Id),
        (LINE_TABLE, TEXT_ROW_WIDTHS[0] as usize + 4, 2, Error::Id),
        (LINE_TABLE, 8, u32::MAX, Error::Metadata),
        (LINE_TABLE, 12, 2, Error::Metadata),
        (LINE_TABLE, 16, 2, Error::SourceMap),
        (LINE_TABLE, 20, 1, Error::Speaker),
        (CHOICE_TABLE, 16, u32::MAX, Error::SourceMap),
        (CHOICE_TABLE, 24, 4, Error::Flags),
        (CHOICE_TABLE, 24, 0, Error::Flags),
        (CHOICE_TABLE, 36, 1, Error::Flags),
        (CHOICE_TABLE, 44, 2, Error::Target),
        (CHOICE_TABLE, 48, 1, Error::Target),
        (CHOICE_TABLE, CHOICE_WIDTH + 48, 1, Error::Target),
        (CHOICE_TABLE, 52, 3, Error::Echo),
        (CHOICE_TABLE, 52, 0, Error::Echo),
        (CHOICE_TABLE, CHOICE_WIDTH + 56, 1, Error::Echo),
        (CHOICE_TABLE, 60, 0, Error::Echo),
        (CHOICE_TABLE, 60, 1, Error::String),
        (CHOICE_TABLE, CHOICE_WIDTH + 28, u32::MAX, Error::String),
        (CHOICE_TABLE, CHOICE_WIDTH + 40, 0, Error::Reason),
        (
            LINE_LOOKUP_TABLE,
            8,
            2,
            Error::Lookup(LookupError::TargetIndex),
        ),
        (
            LINE_LOOKUP_TABLE,
            8,
            0,
            Error::Lookup(LookupError::TargetId),
        ),
        (
            CHOICE_LOOKUP_TABLE,
            8,
            0,
            Error::Lookup(LookupError::TargetId),
        ),
    ] {
        let mut malformed = bytes.clone();
        set(&mut malformed, table, field, value);
        assert_rejected(&malformed, budget, error);
    }
}

#[test]
fn rejects_lookup_order_and_cross_kind_clashes() {
    let mut payload = text_payload();
    payload.choices[1].id = "  a  ".try_into().unwrap();
    let mut entries = payload.choice_lookup.as_slice().to_vec();
    entries[0].id = payload.choices[1].id.clone();
    payload.choice_lookup = ChoiceLookupTable::new(entries).unwrap();
    let (bytes, budget) = fixture::encode(&CompiledDialogue::new(payload));
    assert_rejected(&bytes, budget, Error::Lookup(LookupError::LineChoiceClash));

    let (mut bytes, budget) = fixture::encode(&CompiledDialogue::new(text_payload()));
    let start = table_start(&bytes, LINE_LOOKUP_TABLE);
    let width = index(LOOKUP_WIDTH).unwrap();
    bytes[start..start + 2 * width].rotate_left(width);
    assert_rejected(&bytes, budget, Error::Lookup(LookupError::Order));
}

#[test]
fn checks_condition_prefix_kind_and_ordinals() {
    let dialogue = CompiledDialogue::new(text_payload());
    let (bytes, budget) = fixture::encode(&dialogue);
    for root in [0, 2, 3, u32::MAX - 1] {
        let mut malformed = bytes.clone();
        set(&mut malformed, CHOICE_TABLE, 2 * CHOICE_WIDTH + 20, root);
        assert_rejected(&malformed, budget, Error::Condition);
    }

    let first = condition_roots(&dialogue.choices).next().unwrap();
    let (wrong_kind, budget) = fixture::pack(&dialogue, &[first, Root::DirectCall(&call("later"))]);
    assert_rejected(&wrong_kind, budget, Error::Condition);
    let (missing, budget) = fixture::pack(&dialogue, &[first]);
    assert_rejected(&missing, budget, Error::Condition);
}

#[test]
fn checks_interpolation_count_against_actual_text_rows() {
    let dialogue = CompiledDialogue::new(text_payload());
    let roots: Vec<_> = condition_roots(&dialogue.choices).collect();
    let (malformed, budget) =
        fixture::pack_with_interpolation_choices(&dialogue, &roots, &dialogue.choices[..2]);
    assert_rejected(
        &malformed,
        budget,
        Error::Interpolation(InterpolationError::Table),
    );
}

#[test]
fn shared_budget_charges_aliased_source_text_for_each_choice() {
    let mut payload = text_payload();
    let long_source = "x".repeat(64 * 1024);
    payload.choices[0].availability_requirement_source_text = Some(long_source.clone());
    let (mut bytes, exact_budget) = fixture::encode(&CompiledDialogue::new(payload));
    let mut budget = StringBudget::new(exact_budget);
    with_rows(&bytes, &mut budget, |rows, _, _| {
        let source = rows
            .choice(ChoiceIndex::new(0))
            .unwrap()
            .availability_requirement_source_text;
        assert_eq!(source, Some(long_source.as_str()));
    })
    .unwrap();
    assert_eq!(budget.remaining(), 0);
    assert_rejected(&bytes, exact_budget - 1, Error::StringBudget);

    let table = table_start(&bytes, CHOICE_TABLE);
    bytes.copy_within(table + 28..table + 36, table + CHOICE_WIDTH + 28);
    let pool_len = Envelope::read(&bytes, &WIDTHS).unwrap().body_strings.len();
    assert_rejected(&bytes, pool_len, Error::StringBudget);
}

#[test]
fn encode_rolls_back_pool_on_reserved_index_and_offset_overflow() {
    let mut payload = text_payload();
    let mut pool = String::from("prefix");
    payload.lines[1].speaker = Some(SpeakerIndex::new(u32::MAX));
    assert_eq!(
        encode(&payload.lines, &payload.choices, &mut pool, 30),
        Err(Error::Table)
    );
    assert_eq!(pool, "prefix");

    payload.lines[1].speaker = None;
    assert_eq!(
        encode(&payload.lines, &payload.choices, &mut pool, u32::MAX - 10),
        Err(Error::Envelope(EnvelopeError::Size)),
    );
    assert_eq!(pool, "prefix");
}

#[test]
fn zero_lines_and_choices_keep_empty_lookups_and_leave_roots_available() {
    let mut payload = text_payload();
    payload.lines.clear();
    payload.choices.clear();
    payload.line_lookup = Default::default();
    payload.choice_lookup = Default::default();
    let (bytes, budget) = fixture::encode(&CompiledDialogue::new(payload));
    let mut budget = StringBudget::new(budget);
    with_rows(&bytes, &mut budget, |rows, conditions, _| {
        assert_eq!((rows.counts().lines, rows.counts().choices), (0, 0));
        assert!(rows.line(LineIndex::new(0)).is_none());
        assert!(rows.choice(ChoiceIndex::new(0)).is_none());
        assert_eq!(rows.line_lookup().find("line"), None);
        assert_eq!(rows.choice_lookup().find("choice"), None);
        assert_eq!(rows.consumed_roots(), 0);
        assert_eq!(conditions.len(), 1);
    })
    .unwrap();
    assert_eq!(budget.remaining(), 0);
}

#[test]
fn interpolation_row_and_lookup_aliases_share_the_same_budget() {
    use crate::compiled::CompiledInterpolationMode;

    let mut payload = text_payload();
    let long_id = format!("鍵{}", "x".repeat(16 * 1024));
    let line = &mut payload.lines[0];
    line.source_text.clone_from(&long_id);
    line.authored_source_text.clone_from(&long_id);
    line.interpolation_mode = CompiledInterpolationMode::Legacy;
    line.plural_source_text = None;
    line.authored_plural_source_text = None;
    line.interpolation_bindings.clear();
    let (mut bytes, mut exact_budget) = fixture::encode(&CompiledDialogue::new(payload));
    let envelope = Envelope::read(&bytes, &WIDTHS).unwrap();
    let offset = envelope.pool_offset
        + u32::try_from(envelope.body_strings.find(&long_id).unwrap()).unwrap();
    let len = u32::try_from(long_id.len()).unwrap();
    let pool_len = envelope.body_strings.len();
    for (table, field) in [
        (LINE_TABLE, 0),
        (LINE_LOOKUP_TABLE, LOOKUP_WIDTH as usize),
        (CHOICE_TABLE, 56),
    ] {
        let previous = word(&bytes, table_start(&bytes, table) + field + 4).unwrap();
        exact_budget += long_id.len() - index(previous).unwrap();
        set(&mut bytes, table, field, offset);
        set(&mut bytes, table, field + 4, len);
    }
    assert_rejected(&bytes, pool_len, Error::Lookup(LookupError::String));

    assert_rejected(&bytes, exact_budget - 1, Error::StringBudget);
    let mut exact_budget = StringBudget::new(exact_budget);
    with_rows(&bytes, &mut exact_budget, |rows, _, _| {
        let line = rows.line(LineIndex::new(0)).unwrap();
        assert_eq!(line.interpolation.singular.decoded, long_id);
        assert!(std::ptr::eq(line.id, line.interpolation.singular.decoded));
        let (id, ordinal) = rows.line_lookup().entry(1).unwrap();
        assert!(std::ptr::eq(id, line.id));
        assert_eq!(ordinal, 0);
        assert_eq!(
            rows.choice(ChoiceIndex::new(0)).unwrap().echo,
            EchoView::ExplicitLine(&long_id)
        );
    })
    .unwrap();
    assert_eq!(exact_budget.remaining(), 0);
}
