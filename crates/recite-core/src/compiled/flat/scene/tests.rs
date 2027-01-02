use crate::compiled::{
    BlockIndex, ChoiceIndex, CompiledArgument, CompiledAvailabilityReasonArgBinding,
    CompiledAvailabilityReasonArgValue, CompiledChoiceEcho, CompiledConditionAvailabilityReason,
    CompiledConditionCall, CompiledConditionExpression, CompiledDialogue, CompiledDialoguePayload,
    CompiledStatementKind, EffectIndex, LineIndex, MatchArmIndex, MetadataIndex, SchemaFingerprint,
    SourceFileIndex, SourceMapIndex, SpeakerIndex, StatementIndex, canonical_source_fingerprint,
    decode_compiled_dialogue_messagepack, encode_compiled_dialogue_messagepack,
};
use crate::{ScalarValue, Value};

use super::super::argument::ArgumentView;
use super::super::availability_reason::ReasonValueView;
use super::super::block_speaker::{BLOCK_TABLE, BlockSpeakerError};
use super::super::condition::{NodeView, RootView};
use super::super::effect::EFFECT_TABLE;
use super::super::lookup::CHOICE_LOOKUP_TABLE;
use super::super::metadata::{METADATA_TABLE, MetadataError, MetadataValueView};
use super::super::scalar::ScalarView;
use super::super::scene_header::SchemaFingerprintView;
use super::super::source_files::SOURCE_FILE_TABLE;
use super::super::statements::{
    ARM_TABLE, Pattern, STATEMENT_TABLE, StatementError, StatementKind,
};
use super::super::tests::fixture::statement_payload;
use super::super::text_rows::{CHOICE_TABLE, EchoView, LINE_TABLE, TextRowError};
use super::super::{ENTRY_LEN, PREFIX_LEN, index, word};
use super::{Envelope, Scene, SceneError, TABLE_COUNT, WIDTHS, encode};

fn all_tables() -> CompiledDialoguePayload {
    let mut payload = statement_payload();
    payload.header.schema_fingerprint =
        SchemaFingerprint::Fingerprint(canonical_source_fingerprint("schema"));
    payload.blocks[0].default_speaker = Some(SpeakerIndex::new(0));
    payload.metadata[0].value =
        Value::Array(vec![ScalarValue::from("door"), ScalarValue::Integer(3)]);
    payload.effects[0].args = vec![CompiledArgument::Value(ScalarValue::from("handle"))];
    payload.availability_reasons[0].template = "Find {key}".into();
    payload.condition_availability_reasons = vec![CompiledConditionAvailabilityReason {
        function: "has_key".into(),
        reason: payload.availability_reasons[0].id.clone(),
        args: vec![CompiledAvailabilityReasonArgBinding {
            name: "key".into(),
            value: CompiledAvailabilityReasonArgValue::ConditionArg(0),
        }],
    }];
    let Some(CompiledConditionExpression::Call(call)) =
        &mut payload.choices[0].availability_requirement
    else {
        panic!("expected choice condition call");
    };
    call.args
        .push(CompiledArgument::Value(ScalarValue::from("copper")));
    let CompiledStatementKind::Match { scrutinee, .. } = &mut payload.statements[1].kind else {
        panic!("expected a match");
    };
    scrutinee
        .args
        .push(CompiledArgument::Identifier("door".into()));
    payload
}

fn set(bytes: &mut [u8], table: usize, field: usize, value: u32) {
    let start = index(word(bytes, PREFIX_LEN + ENTRY_LEN * table).unwrap()).unwrap() + field;
    bytes[start..start + 4].copy_from_slice(&value.to_le_bytes());
}

fn assert_borrowed(bytes: &[u8], view: &[u8]) {
    let start = view
        .as_ptr()
        .addr()
        .checked_sub(bytes.as_ptr().addr())
        .unwrap();
    assert!(std::ptr::eq(view, &bytes[start..start + view.len()]));
}

fn assert_condition_roots(scene: &Scene<'_>, owned: &CompiledDialogue, bytes: &[u8]) {
    let check_call = |index, expected: &CompiledConditionCall| {
        let call = scene.conditions.call(index).unwrap();
        assert_borrowed(bytes, call.function.as_bytes());
        assert_eq!(call.function, expected.function);
        assert_eq!(call.args.iter().len(), expected.args.len());
        for (actual, expected) in call.args.iter().zip(&expected.args) {
            match (actual.unwrap(), expected) {
                (ArgumentView::Identifier(name), CompiledArgument::Identifier(id)) => {
                    assert_eq!(name, id)
                }
                (
                    ArgumentView::Value(ScalarView::String(text)),
                    CompiledArgument::Value(ScalarValue::String(value)),
                ) => assert_eq!(text, value),
                pair => panic!("unexpected fixture arguments {pair:?}"),
            }
        }
    };
    let check_expression = |root, expected: &CompiledConditionExpression| {
        let RootView::Expression(node) = scene.conditions.root(root).unwrap() else {
            panic!("expected expression");
        };
        let (NodeView::Call(index), CompiledConditionExpression::Call(call)) =
            (scene.conditions.node(node).unwrap(), expected)
        else {
            panic!("expected a call expression");
        };
        check_call(index, call);
    };
    for (ordinal, choice) in (0..).zip(&owned.choices) {
        let row = scene.text.choice(ChoiceIndex::new(ordinal)).unwrap();
        match (
            row.availability_requirement,
            &choice.availability_requirement,
        ) {
            (Some(root), Some(condition)) => check_expression(root, condition),
            (None, None) => {}
            _ => panic!("choice condition presence changed"),
        }
    }
    for (ordinal, statement) in (0..).zip(&owned.statements) {
        let row = scene
            .statements
            .statement(StatementIndex::new(ordinal))
            .unwrap();
        match &statement.kind {
            CompiledStatementKind::If { condition, .. } => {
                let StatementKind::If { root, .. } = row.kind else {
                    panic!("expected if")
                };
                check_expression(root, condition);
            }
            CompiledStatementKind::Match { scrutinee, .. } => {
                let StatementKind::Match { root, .. } = row.kind else {
                    panic!("expected match")
                };
                let RootView::DirectCall(index) = scene.conditions.root(root).unwrap() else {
                    panic!("expected match call");
                };
                check_call(index, scrutinee);
            }
            _ => {}
        }
    }
}

#[test]
fn all_32_tables_match_v0_and_borrow_from_the_input() {
    let original = CompiledDialogue::new(all_tables());
    let v0 = encode_compiled_dialogue_messagepack(&original).unwrap();
    let owned = decode_compiled_dialogue_messagepack(&v0).unwrap();
    let bytes = encode(&original).unwrap();
    assert_eq!(encode(&owned).unwrap(), bytes);

    let scene = Scene::read(&bytes).unwrap();
    let envelope = Envelope::read(&bytes, &WIDTHS).unwrap();
    assert_eq!(TABLE_COUNT, 32);
    for ordinal in 0..TABLE_COUNT {
        assert!(
            envelope.table(ordinal).unwrap().row_count > 0,
            "empty table {ordinal}"
        );
    }
    let mut budget = envelope.body_strings.len();
    Scene::read_tables(&envelope, &mut budget).unwrap();
    assert_eq!(budget, 0);
    assert_eq!(scene.header.asset_id, owned.header.asset_id.as_str());
    assert_eq!(
        scene.header.compiler_version,
        owned.header.compiler_version.as_str()
    );
    assert_eq!(
        scene.header.source_map_id,
        owned.header.source_map_id.as_str()
    );
    assert_eq!(scene.header.default_block, owned.default_block);
    let SchemaFingerprintView::Fingerprint { algorithm, digest } = scene.header.schema_fingerprint
    else {
        panic!("missing schema digest");
    };
    let SchemaFingerprint::Fingerprint(expected) = &owned.header.schema_fingerprint else {
        panic!("missing v0 schema digest");
    };
    assert_eq!(
        (algorithm, digest),
        (expected.algorithm().as_str(), expected.digest().as_bytes())
    );
    assert_borrowed(&bytes, digest);
    assert_borrowed(&bytes, scene.header.asset_id.as_bytes());

    let source = scene
        .source_map
        .sources()
        .get(SourceFileIndex::new(0))
        .unwrap();
    let expected = &owned.sources[0];
    assert_eq!(
        (source.path, source.algorithm, source.digest),
        (
            expected.path.as_str(),
            expected.fingerprint.algorithm().as_str(),
            expected.fingerprint.digest().as_bytes(),
        )
    );
    assert_borrowed(&bytes, source.digest);
    let span = scene.source_map.get(SourceMapIndex::new(1)).unwrap();
    let expected = &owned.source_maps[1].span;
    assert_eq!(
        (span.file, span.start, span.end),
        (expected.file.as_str(), expected.start, expected.end)
    );
    assert!(std::ptr::eq(span.file, source.path));

    let block = scene.blocks.block(BlockIndex::new(0)).unwrap();
    let expected = &owned.blocks[0];
    assert_eq!(
        (
            block.id,
            block.source_file,
            block.statements,
            block.metadata,
            block.default_speaker,
            block.source_map
        ),
        (
            expected.id.as_str(),
            expected.source_file,
            expected.statements,
            expected.metadata,
            expected.default_speaker,
            expected.source_map
        )
    );
    assert_eq!(scene.blocks.block_lookup.find(block.id), Some(0));
    assert_eq!(
        scene
            .blocks
            .speaker(block.default_speaker.unwrap())
            .unwrap(),
        owned.speakers[0].id.as_str()
    );
    assert_borrowed(&bytes, block.id.as_bytes());

    let entry = scene.metadata.get(MetadataIndex::new(0)).unwrap();
    assert_eq!(
        (entry.key, entry.source_map),
        (owned.metadata[0].key.as_str(), owned.metadata[0].source_map)
    );
    let MetadataValueView::Array(values) = entry.value else {
        panic!("expected array");
    };
    assert!(
        values
            .iter()
            .eq([Ok(ScalarView::String("door")), Ok(ScalarView::Integer(3))])
    );
    let effect = scene.effects.get(EffectIndex::new(0)).unwrap();
    let expected = &owned.effects[0];
    assert_eq!(
        (effect.id, effect.function, effect.mode, effect.source_map),
        (
            expected.id.as_str(),
            expected.function.as_str(),
            expected.mode,
            expected.source_map
        )
    );
    assert!(
        effect
            .args
            .iter()
            .eq([Ok(ArgumentView::Value(ScalarView::String("handle")))])
    );
    let reason = scene.reasons.find_reason("missing").unwrap();
    let mapping = scene.reasons.find_mapping("has_key").unwrap();
    assert_eq!(reason.template, owned.availability_reasons[0].template);
    assert!(std::ptr::eq(mapping.reason, reason.id));
    let binding = mapping.args.iter().next().unwrap().unwrap();
    assert_eq!(
        (binding.name, binding.value),
        ("key", ReasonValueView::ConditionArg(0))
    );
    assert_borrowed(&bytes, binding.name.as_bytes());

    assert_eq!(scene.text.counts().lines, 2);
    assert_eq!(scene.text.counts().choices, 3);
    for (ordinal, expected) in (0..).zip(&owned.lines) {
        let line = scene.text.line(LineIndex::new(ordinal)).unwrap();
        assert_eq!(scene.text.line_lookup().find(line.id), Some(ordinal));
        assert_eq!(line.id, expected.id.as_str());
        assert_eq!(line.interpolation.mode, expected.interpolation_mode);
        assert_eq!(line.interpolation.singular.decoded, expected.source_text);
        assert_eq!(
            line.interpolation.singular.authored,
            expected.authored_source_text
        );
        assert_eq!(
            line.interpolation.plural.map(|pair| pair.decoded),
            expected.plural_source_text.as_deref()
        );
        assert_borrowed(&bytes, line.interpolation.singular.decoded.as_bytes());
    }
    let choice = scene.text.choice(ChoiceIndex::new(0)).unwrap();
    assert_eq!(scene.text.choice_lookup().find(choice.id), Some(0));
    assert_eq!(
        choice.echo,
        EchoView::ExplicitLine(owned.lines[0].id.as_str())
    );
    assert_eq!(
        scene
            .text
            .choice(ChoiceIndex::new(1))
            .unwrap()
            .availability_reason_override,
        Some(reason.id)
    );
    assert_condition_roots(&scene, &owned, &bytes);

    let StatementKind::If { root: if_root, .. } = scene
        .statements
        .statement(StatementIndex::new(0))
        .unwrap()
        .kind
    else {
        panic!("expected if");
    };
    let StatementKind::Match {
        root: match_root,
        arms,
    } = scene
        .statements
        .statement(StatementIndex::new(1))
        .unwrap()
        .kind
    else {
        panic!("expected match");
    };
    assert_eq!(
        (
            scene.text.consumed_roots(),
            if_root,
            match_root,
            scene.conditions.len()
        ),
        (2, 2, 3, 6)
    );
    let first = scene.statements.arm(arms.start).unwrap();
    let Pattern::Variant(value) = first.pattern else {
        panic!("expected match variant");
    };
    assert_eq!(value, "鍵");
    assert_borrowed(&bytes, value.as_bytes());
    assert_eq!(
        scene.statements.arm(MatchArmIndex::new(4)).unwrap().owner,
        None
    );
}

#[test]
fn wrong_cross_table_links_are_rejected_by_the_reader_and_encoder() {
    let bytes = encode(&CompiledDialogue::new(all_tables())).unwrap();
    for (table, field, value, error) in [
        (
            0,
            12,
            1,
            SceneError::Blocks(BlockSpeakerError::DefaultBlock),
        ),
        (
            BLOCK_TABLE,
            12,
            99,
            SceneError::Blocks(BlockSpeakerError::Statements),
        ),
        (
            EFFECT_TABLE,
            28,
            2,
            SceneError::Effects(super::EffectError::SourceMap),
        ),
        (LINE_TABLE, 20, 1, SceneError::Text(TextRowError::Speaker)),
        (
            CHOICE_TABLE,
            20,
            2,
            SceneError::Text(TextRowError::Condition),
        ),
        (
            STATEMENT_TABLE,
            4,
            0,
            SceneError::Statements(StatementError::Root),
        ),
        (
            ARM_TABLE,
            24,
            0,
            SceneError::Statements(StatementError::Owner),
        ),
    ] {
        let mut changed = bytes.clone();
        set(&mut changed, table, field, value);
        assert_eq!(Scene::read(&changed).unwrap_err(), error);
    }
    let mut changed = bytes;
    set(&mut changed, CHOICE_LOOKUP_TABLE, 8, 99);
    assert!(matches!(
        Scene::read(&changed),
        Err(SceneError::Text(TextRowError::Lookup(_)))
    ));

    let mut payload = all_tables();
    payload.lines[0].speaker = Some(SpeakerIndex::new(3));
    let owned = CompiledDialogue::new(payload.clone());
    assert!(encode_compiled_dialogue_messagepack(&owned).is_err());
    assert_eq!(encode(&owned), Err(SceneError::Text(TextRowError::Speaker)));
    payload.lines[0].speaker = None;
    payload.choices[0].echo = CompiledChoiceEcho::ExplicitLine("unknown".try_into().unwrap());
    let owned = CompiledDialogue::new(payload);
    assert!(encode_compiled_dialogue_messagepack(&owned).is_err());
    assert_eq!(encode(&owned), Err(SceneError::Text(TextRowError::Echo)));
}

#[test]
fn source_path_and_metadata_aliases_spend_one_scene_budget() {
    let mut payload = all_tables();
    let path = format!("{}.recite", "x".repeat(16 * 1024));
    payload.sources[0].path.clone_from(&path);
    for map in &mut payload.source_maps {
        map.span.file.clone_from(&path);
    }
    let key_len = payload.metadata[0].key.len();
    let mut bytes = encode(&CompiledDialogue::new(payload)).unwrap();
    let envelope = Envelope::read(&bytes, &WIDTHS).unwrap();
    let source = envelope.table(SOURCE_FILE_TABLE).unwrap().row(0).unwrap();
    let (offset, len) = (word(source, 0).unwrap(), word(source, 4).unwrap());
    let exact = envelope.body_strings.len() + path.len() - key_len;
    set(&mut bytes, METADATA_TABLE, 0, offset);
    set(&mut bytes, METADATA_TABLE, 4, len);
    assert_eq!(
        Scene::read(&bytes).unwrap_err(),
        SceneError::Metadata(MetadataError::StringBudget)
    );

    let envelope = Envelope::read(&bytes, &WIDTHS).unwrap();
    let mut budget = exact;
    let scene = Scene::read_tables(&envelope, &mut budget).unwrap();
    assert_eq!(budget, 0);
    let key = scene.metadata.get(MetadataIndex::new(0)).unwrap().key;
    assert!(std::ptr::eq(
        key,
        scene
            .source_map
            .sources()
            .path(SourceFileIndex::new(0))
            .unwrap()
    ));
    assert!(matches!(
        Scene::read_tables(&envelope, &mut (exact - 1)),
        Err(SceneError::Statements(StatementError::StringBudget))
    ));
}

#[test]
fn header_labels_keep_body_bytes_and_digest_changes_replan() {
    let mut payload = all_tables();
    let original = encode(&CompiledDialogue::new(payload.clone())).unwrap();
    payload.header.asset_id = crate::compiled::CompiledAssetId::new("other/scene.recitec").unwrap();
    let renamed = encode(&CompiledDialogue::new(payload.clone())).unwrap();
    let original = Envelope::read(&original, &WIDTHS).unwrap();
    let labels = Envelope::read(&renamed, &WIDTHS).unwrap();
    assert_eq!(labels.pool_offset, original.pool_offset);
    assert_eq!(labels.body_strings, original.body_strings);
    for ordinal in 1..TABLE_COUNT {
        assert_eq!(labels.table(ordinal), original.table(ordinal));
    }
    payload.header.schema_fingerprint = SchemaFingerprint::NoSchema;
    let no_digest = encode(&CompiledDialogue::new(payload)).unwrap();
    let no_digest = Envelope::read(&no_digest, &WIDTHS).unwrap();
    assert!(no_digest.pool_offset < labels.pool_offset);
    assert_eq!(no_digest.body_strings, labels.body_strings);
}
