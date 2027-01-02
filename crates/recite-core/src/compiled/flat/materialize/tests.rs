use crate::compiled::{
    ChoiceRange, CompiledDialogue, CompiledStatementKind, MAX_COMPILED_CONDITION_DEPTH,
    StatementRange,
};
use crate::{ScalarValue, compiled::views::ScalarView};

use super::super::{
    encode_compiled_dialogue,
    tests::fixture::all_tables,
    views::{ConditionView, DialogueReadError},
};
use super::*;

#[test]
fn shared_projections_agree_for_mixed_rows_and_released_legacy_asset() {
    use crate::compiled::CompiledConditionExpression::{And, Call, Not, Or};

    let mut mixed = all_tables();
    let CompiledStatementKind::If { condition, .. } = &mut mixed.statements[0].kind else {
        panic!("expected a branch");
    };
    let call = super::super::tests::fixture::call;
    *condition = And(vec![
        Or(vec![condition.clone(), Call(call("open"))]),
        Not(Box::new(Call(call("locked")))),
    ]);
    let released =
        include_bytes!("../../../../../../tests/support/literal_brackets_0_3_1.flat.recitec");
    for owned in [
        CompiledDialogue::new(mixed),
        FlatDialogue::read(released)
            .unwrap()
            .materialize_dialogue()
            .unwrap(),
    ] {
        let bytes = encode_compiled_dialogue(&owned).unwrap();
        let flat = FlatDialogue::read(&bytes).unwrap();
        let a = DialogueRef::from(&owned);
        let b = DialogueRef::from(&flat);
        assert_eq!(a.header(), b.header());
        assert_eq!(a.source_digest(), b.source_digest());
        assert_eq!(a.default_block(), b.default_block());
        assert_eq!(
            a.content_fingerprint().unwrap(),
            b.content_fingerprint().unwrap()
        );
        assert!(std::ptr::eq(
            b.content_fingerprint().unwrap(),
            flat.content_fingerprint()
        ));

        assert_eq!(
            a.sources().iter().collect::<Result<Vec<_>, _>>().unwrap(),
            b.sources().iter().collect::<Result<Vec<_>, _>>().unwrap()
        );
        assert_eq!(
            a.blocks().iter().collect::<Result<Vec<_>, _>>().unwrap(),
            b.blocks().iter().collect::<Result<Vec<_>, _>>().unwrap()
        );
        for block in a.blocks().iter() {
            let block = block.unwrap();
            assert_eq!(a.block_index(block.id), b.block_index(block.id));
        }

        let statement_count = u32::try_from(a.statements().len()).unwrap();
        assert_eq!(
            control::statements(a, statement_count).unwrap(),
            control::statements(b, statement_count).unwrap()
        );
        let arm_count = u32::try_from(owned.match_arms.len()).unwrap();
        assert_eq!(
            control::match_arms(a, arm_count).unwrap(),
            control::match_arms(b, arm_count).unwrap()
        );
        let line_count = u32::try_from(owned.lines.len()).unwrap();
        let choice_count = u32::try_from(owned.choices.len()).unwrap();
        assert_eq!(
            text::lines(a, line_count).unwrap(),
            text::lines(b, line_count).unwrap()
        );
        assert_eq!(
            text::choices(a, choice_count).unwrap(),
            text::choices(b, choice_count).unwrap()
        );
        let empty_tail = ChoiceRange::new(ChoiceIndex::new(choice_count), 0);
        assert!(b.choices(empty_tail).unwrap().is_empty());
        let past_end = ChoiceRange::new(ChoiceIndex::new(choice_count + 1), 0);
        assert!(matches!(
            b.choices(past_end),
            Err(DialogueReadError::Range { .. })
        ));
        for line in &owned.lines {
            assert_eq!(
                a.line_index(line.id.as_str()),
                b.line_index(line.id.as_str())
            );
        }
        for choice in &owned.choices {
            assert_eq!(
                a.choice_index(choice.id.as_str()),
                b.choice_index(choice.id.as_str())
            );
        }

        for ordinal in 0..u32::try_from(owned.speakers.len()).unwrap() {
            assert_eq!(
                a.speaker(SpeakerIndex::new(ordinal)),
                b.speaker(SpeakerIndex::new(ordinal))
            );
        }
        for ordinal in 0..u32::try_from(owned.source_maps.len()).unwrap() {
            assert_eq!(
                a.source_span(SourceMapIndex::new(ordinal)),
                b.source_span(SourceMapIndex::new(ordinal))
            );
        }
        for (owned, flat) in a.effects().iter().zip(b.effects().iter()) {
            let (owned, flat) = (owned.unwrap(), flat.unwrap());
            assert_eq!(
                (owned.id, owned.mode, owned.function, owned.source_map),
                (flat.id, flat.mode, flat.function, flat.source_map)
            );
            assert_eq!(
                control::arguments(owned.args).unwrap(),
                control::arguments(flat.args).unwrap()
            );
        }
        let range = crate::compiled::MetadataRange::new(
            MetadataIndex::new(0),
            u32::try_from(owned.metadata.len()).unwrap(),
        );
        for (owned, flat) in a
            .metadata(range)
            .unwrap()
            .iter()
            .zip(b.metadata(range).unwrap().iter())
        {
            let normalize = |value: MetadataValueView<'_>| match value {
                MetadataValueView::Scalar(value) => Value::Scalar(value.into()),
                MetadataValueView::Array(values) => {
                    Value::Array(values.iter().map(|value| value.unwrap().into()).collect())
                }
            };
            let (owned, flat) = (owned.unwrap(), flat.unwrap());
            assert_eq!(
                (owned.key, owned.source_map, normalize(owned.value)),
                (flat.key, flat.source_map, normalize(flat.value))
            );
        }
        for reason in &owned.availability_reasons {
            let id = reason.id.as_str();
            assert_eq!(a.availability_reason(id), b.availability_reason(id));
        }
        for mapping in &owned.condition_availability_reasons {
            let read = |view: DialogueRef<'_>| {
                text::mapping_payload(
                    view.condition_availability_reason(&mapping.function)
                        .unwrap(),
                )
                .unwrap()
            };
            assert_eq!(read(a), read(b));
        }
        assert_eq!(flat.materialize_dialogue().unwrap(), owned);
        assert_borrowed(&flat, &bytes);
    }
}

fn assert_borrowed<'short, 'bytes: 'short>(
    asset: &'short FlatDialogue<'bytes>,
    bytes: &'bytes [u8],
) {
    fn send_sync_copy<T: Send + Sync + Copy>(_: T) {}

    let contains = |value: &str| {
        let start = value.as_ptr() as usize;
        let input = bytes.as_ptr() as usize;
        assert!(input <= start && start + value.len() <= input + bytes.len());
    };
    let view = DialogueRef::from(asset);
    send_sync_copy(view);
    let sources = view.sources().iter();
    for source in sources {
        contains(source.unwrap().path);
    }
    let text = view
        .line(LineIndex::new(0))
        .unwrap()
        .interpolation
        .singular
        .decoded;
    contains(text);
    assert!(std::ptr::eq(
        text,
        asset.line_source_text(LineIndex::new(0)).unwrap()
    ));
}

#[test]
fn owned_borrows_and_ranges_preserve_bounds_for_even_empty_windows() {
    let owned = CompiledDialogue::new(all_tables());
    let view = DialogueRef::from(&owned);
    let text = view
        .line(LineIndex::new(0))
        .unwrap()
        .interpolation
        .singular
        .decoded;
    assert!(std::ptr::eq(text, owned.lines[0].source_text.as_str()));

    let len = u32::try_from(owned.choices.len()).unwrap();
    assert!(
        view.choices(ChoiceRange::new(ChoiceIndex::new(len), 0))
            .unwrap()
            .is_empty()
    );
    for (start, count) in [(len + 1, 0), (len, 1), (u32::MAX, u32::MAX)] {
        assert!(matches!(
            view.choices(ChoiceRange::new(ChoiceIndex::new(start), count)),
            Err(DialogueReadError::Range { .. })
        ));
    }
    assert!(matches!(
        view.statements_in(StatementRange::new(
            crate::compiled::StatementIndex::new(u32::MAX),
            0
        )),
        Err(DialogueReadError::Range { .. })
    ));
    assert!(matches!(
        view.line(LineIndex::new(u32::MAX)),
        Err(DialogueReadError::Index { .. })
    ));
    let mut empty = all_tables();
    empty.statements.clear();
    empty.choices.clear();
    let empty = CompiledDialogue::new(empty);
    let view = DialogueRef::from(&empty);
    assert!(view.statements().is_empty());
    assert!(
        view.choices(ChoiceRange::new(ChoiceIndex::new(0), 0))
            .unwrap()
            .is_empty()
    );
}

#[test]
fn incomplete_owned_lookups_are_not_genuine_misses() {
    let owned = CompiledDialogue::new(all_tables());
    let view = DialogueRef::from(&owned);
    assert_eq!(view.block_index("missing"), Ok(None));
    assert_eq!(view.line_index("missing"), Ok(None));
    assert_eq!(view.choice_index("missing"), Ok(None));

    let mut payload = owned.into_payload();
    payload.block_lookup = BlockLookupTable::default();
    payload.line_lookup = LineLookupTable::default();
    payload.choice_lookup = ChoiceLookupTable::default();
    let owned = CompiledDialogue::new(payload);
    let view = DialogueRef::from(&owned);
    assert!(view.block_index(owned.blocks[0].id.as_str()).is_err());
    assert!(view.line_index(owned.lines[0].id.as_str()).is_err());
    assert!(view.choice_index(owned.choices[0].id.as_str()).is_err());
}

#[test]
fn condition_views_stop_at_the_owned_depth_limit() {
    let mut payload = all_tables();
    let CompiledStatementKind::If { condition, .. } = &mut payload.statements[0].kind else {
        panic!("expected a branch");
    };
    let mut nested = condition.clone();
    for _ in 0..=MAX_COMPILED_CONDITION_DEPTH {
        nested = crate::compiled::CompiledConditionExpression::Not(Box::new(nested));
    }
    *condition = nested;
    let owned = CompiledDialogue::new(payload);
    let first = DialogueRef::from(&owned).statements().get(0).unwrap();
    let super::super::views::StatementKindView::If { mut condition, .. } = first.kind else {
        panic!("expected a branch");
    };
    for _ in 0..=MAX_COMPILED_CONDITION_DEPTH {
        let ConditionView::Not(child) = condition.view().unwrap() else {
            panic!("expected a nested condition");
        };
        condition = child;
    }
    assert!(condition.view().is_err());
}

#[test]
fn scalar_projection_preserves_float_bits() {
    let mut payload = all_tables();
    payload.metadata[0].value = Value::Scalar(ScalarValue::Float(-0.0));
    let owned = CompiledDialogue::new(payload);
    let bytes = encode_compiled_dialogue(&owned).unwrap();
    let flat = FlatDialogue::read(&bytes).unwrap();
    for view in [DialogueRef::from(&owned), DialogueRef::from(&flat)] {
        let MetadataValueView::Scalar(ScalarView::Float(value)) =
            view.metadata_entry(MetadataIndex::new(0)).unwrap().value
        else {
            panic!("expected scalar float metadata");
        };
        assert_eq!(value.to_bits(), (-0.0_f64).to_bits());
    }
    assert!(std::mem::size_of::<DialogueRef<'_>>() <= 2 * std::mem::size_of::<usize>());
}

#[test]
fn source_identity_covers_order_and_each_field() {
    let mut payload = all_tables();
    let mut second = payload.sources[0].clone();
    second.path.push_str(".other");
    payload.sources.push(second);
    let identity = |payload| DialogueRef::from(&CompiledDialogue::new(payload)).source_digest();
    let original = identity(payload.clone());
    payload.sources.reverse();
    assert_ne!(identity(payload.clone()), original);
    payload.sources.reverse();
    let mut changed_path = payload.clone();
    changed_path.sources[1].path.push_str(".renamed");
    assert_ne!(identity(changed_path), original);
    let mut changed_algorithm = payload.clone();
    let fingerprint = &mut changed_algorithm.sources[1].fingerprint;
    *fingerprint = crate::compiled::ContentFingerprint::new(
        crate::compiled::FingerprintAlgorithm::new("other").unwrap(),
        fingerprint.digest().clone(),
    )
    .unwrap();
    assert_ne!(identity(changed_algorithm), original);
    let mut changed_digest = payload.clone();
    changed_digest.sources[1].fingerprint =
        crate::compiled::canonical_source_fingerprint("different bytes");
    assert_ne!(identity(changed_digest), original);
    payload.sources.pop();
    assert_ne!(identity(payload), original);
}
