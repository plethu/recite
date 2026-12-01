use super::support::*;
use recite_core::{
    AvailabilityReasonId, ChoiceId, LineId, ScalarValue, SourcePosition, Value,
    ast::{EffectMode, InterpolationType},
    compiled::{
        ChoiceIndex, ChoiceLookupEntry, ChoiceLookupTable, CompiledArgument,
        CompiledAssetEncodeError, CompiledAvailabilityReason, CompiledAvailabilityReasonArgBinding,
        CompiledAvailabilityReasonArgValue, CompiledChoice, CompiledChoiceEcho,
        CompiledConditionCall, CompiledConditionExpression, CompiledDialogue,
        CompiledDialoguePayload, CompiledDivertTarget, CompiledEffect,
        CompiledInterpolationBinding, CompiledInterpolationMode, CompiledLine,
        CompiledMetadataEntry, CompiledStatement, CompiledStatementKind, LineIndex,
        LineLookupEntry, LineLookupTable, MetadataIndex, SourceMapIndex, TableRange,
        canonical_compiled_dialogue_fingerprint, decode_compiled_dialogue_messagepack,
        encode_compiled_dialogue_messagepack,
    },
};

#[test]
fn mutable_models_are_checked_by_encode_and_fingerprint() {
    let valid = decode_valid();

    let mut metadata = valid.clone();
    metadata.metadata.push(CompiledMetadataEntry {
        key: "score".to_owned(),
        value: Value::Scalar(ScalarValue::Float(f64::NAN)),
        source_map: None,
    });
    assert_rejected(metadata, "float scalar");

    let mut span = valid.clone();
    span.source_maps[0].span.start = SourcePosition::new(2, 1).expect("valid position");
    span.source_maps[0].span.end = Some(SourcePosition::new(1, 1).expect("valid position"));
    assert_rejected(span, "span end precedes span start");

    let mut condition = valid.clone();
    condition.blocks[0].statements.len = 2;
    condition.statements.push(CompiledStatement {
        kind: CompiledStatementKind::If {
            condition: CompiledConditionExpression::Call(CompiledConditionCall {
                function: "bad function".to_owned(),
                args: Vec::new(),
            }),
            then_statements: TableRange::new(recite_core::compiled::StatementIndex::new(0), 0),
            else_statements: TableRange::new(recite_core::compiled::StatementIndex::new(0), 0),
        },
        source_map: SourceMapIndex::new(0),
    });
    assert_rejected(condition, "condition function");

    let mut effect = valid.clone();
    effect.effects.push(CompiledEffect {
        id: recite_core::EffectId::new("effect").expect("valid effect id"),
        mode: EffectMode::Deferred,
        function: "bad function".to_owned(),
        args: Vec::new(),
        source_map: SourceMapIndex::new(0),
    });
    assert_rejected(effect, "effect function");

    let mut argument = valid.clone();
    argument.effects.push(CompiledEffect {
        id: recite_core::EffectId::new("effect").expect("valid effect id"),
        mode: EffectMode::Deferred,
        function: "advance_thread".to_owned(),
        args: vec![CompiledArgument::Identifier("bad argument".to_owned())],
        source_map: SourceMapIndex::new(0),
    });
    assert_rejected(argument, "argument identifier");

    let mut reason = valid.clone();
    reason
        .availability_reasons
        .push(CompiledAvailabilityReason {
            id: AvailabilityReasonId::new("weight_reason").expect("valid reason id"),
            template: "Weight is {weight}.".to_owned(),
        });
    reason.condition_availability_reasons.push(
        recite_core::compiled::CompiledConditionAvailabilityReason {
            function: "can_answer".to_owned(),
            reason: AvailabilityReasonId::new("weight_reason").expect("valid reason id"),
            args: vec![CompiledAvailabilityReasonArgBinding {
                name: "weight".to_owned(),
                value: CompiledAvailabilityReasonArgValue::Literal(ScalarValue::Float(f64::NAN)),
            }],
        },
    );
    assert_rejected(reason, "availability reason float literal");

    let mut mapping = decode_valid();
    mapping
        .availability_reasons
        .push(CompiledAvailabilityReason {
            id: AvailabilityReasonId::new("reason").expect("valid reason id"),
            template: "Reason.".to_owned(),
        });
    mapping.condition_availability_reasons.push(
        recite_core::compiled::CompiledConditionAvailabilityReason {
            function: String::new(),
            reason: AvailabilityReasonId::new("reason").expect("valid reason id"),
            args: Vec::new(),
        },
    );
    assert_rejected(mapping, "condition availability reason function");

    let mut binding = decode_valid();
    binding
        .availability_reasons
        .push(CompiledAvailabilityReason {
            id: AvailabilityReasonId::new("reason").expect("valid reason id"),
            template: "Reason.".to_owned(),
        });
    binding.condition_availability_reasons.push(
        recite_core::compiled::CompiledConditionAvailabilityReason {
            function: "can_answer".to_owned(),
            reason: AvailabilityReasonId::new("reason").expect("valid reason id"),
            args: vec![CompiledAvailabilityReasonArgBinding {
                name: String::new(),
                value: CompiledAvailabilityReasonArgValue::ConditionArg(0),
            }],
        },
    );
    assert_rejected(binding, "availability reason argument name");

    let mut empty_metadata = decode_valid();
    empty_metadata.metadata.push(CompiledMetadataEntry {
        key: String::new(),
        value: Value::Scalar(ScalarValue::Boolean(true)),
        source_map: None,
    });
    assert_rejected(empty_metadata, "metadata key");
}

#[test]
fn canonical_encoding_checks_choice_and_legacy_interpolation_rows() {
    let mut choice = decode_valid();
    choice.choices.push(CompiledChoice {
        id: ChoiceId::new("choice").expect("valid choice id"),
        source_text: "Choose {name}.".to_owned(),
        authored_source_text: "Choose.".to_owned(),
        interpolation_bindings: Vec::new(),
        interpolation_mode: CompiledInterpolationMode::Current,
        metadata: TableRange::new(MetadataIndex::new(0), 0),
        availability_requirement: None,
        availability_requirement_source_text: None,
        availability_reason_override: None,
        target: CompiledDivertTarget::End,
        echo: CompiledChoiceEcho::None,
        source_map: SourceMapIndex::new(0),
    });
    choice.choice_lookup = ChoiceLookupTable::new(vec![ChoiceLookupEntry {
        id: ChoiceId::new("choice").expect("valid choice id"),
        index: ChoiceIndex::new(0),
    }])
    .expect("sorted lookup");
    assert_rejected(choice, "compiled interpolation source text");

    let mut legacy = decode_valid();
    legacy.lines.push(CompiledLine {
        id: LineId::new("legacy").expect("valid line id"),
        source_text: "{missing}".to_owned(),
        plural_source_text: None,
        authored_source_text: "{missing}".to_owned(),
        authored_plural_source_text: None,
        interpolation_bindings: Vec::new(),
        interpolation_mode: CompiledInterpolationMode::Legacy,
        speaker: None,
        metadata: TableRange::new(MetadataIndex::new(0), 0),
        source_map: SourceMapIndex::new(0),
    });
    legacy.line_lookup = LineLookupTable::new(vec![LineLookupEntry {
        id: LineId::new("legacy").expect("valid line id"),
        index: LineIndex::new(0),
    }])
    .expect("sorted lookup");
    let legacy = CompiledDialogue::new(legacy);
    let encoded = encode_compiled_dialogue_messagepack(&legacy).expect("legacy row encodes");
    let decoded = decode_compiled_dialogue_messagepack(&encoded).expect("legacy row decodes");
    assert_eq!(decoded.lines[0].source_text, "{missing}");
    assert_eq!(
        decoded.lines[0].interpolation_mode,
        CompiledInterpolationMode::Legacy
    );

    let mut mismatched_source = legacy.clone().into_payload();
    mismatched_source.lines[0].authored_source_text = "Different".to_owned();
    assert_rejected(
        mismatched_source,
        "legacy interpolation rows require authored and decoded source text to match",
    );

    let mut bound_legacy = legacy.clone().into_payload();
    bound_legacy.lines[0]
        .interpolation_bindings
        .push(CompiledInterpolationBinding {
            name: "missing".to_owned(),
            value: "value".to_owned(),
            value_type: InterpolationType::String,
        });
    assert_rejected(
        bound_legacy,
        "legacy interpolation rows cannot contain interpolation bindings",
    );

    let mut plural_legacy = legacy.clone().into_payload();
    plural_legacy.lines[0].plural_source_text = Some("Many".to_owned());
    plural_legacy.lines[0].authored_plural_source_text = Some("Many".to_owned());
    assert_rejected(
        plural_legacy,
        "legacy interpolation rows cannot contain plural source text",
    );
}

#[test]
fn canonical_fingerprint_includes_interpolation_mode() {
    let mut current = decode_valid();
    current.lines.push(CompiledLine {
        id: LineId::new("line").expect("valid line id"),
        source_text: "Literal text".to_owned(),
        plural_source_text: None,
        authored_source_text: "Literal text".to_owned(),
        authored_plural_source_text: None,
        interpolation_bindings: Vec::new(),
        interpolation_mode: CompiledInterpolationMode::Current,
        speaker: None,
        metadata: TableRange::new(MetadataIndex::new(0), 0),
        source_map: SourceMapIndex::new(0),
    });
    current.line_lookup = LineLookupTable::new(vec![LineLookupEntry {
        id: LineId::new("line").expect("valid line id"),
        index: LineIndex::new(0),
    }])
    .expect("sorted lookup");
    let mut legacy = current.clone();
    legacy.lines[0].interpolation_mode = CompiledInterpolationMode::Legacy;

    let current = CompiledDialogue::new(current);
    let legacy = CompiledDialogue::new(legacy);

    let current_bytes = encode_compiled_dialogue_messagepack(&current).expect("current encodes");
    let legacy_bytes = encode_compiled_dialogue_messagepack(&legacy).expect("legacy encodes");
    assert_ne!(current_bytes, legacy_bytes);
    assert_ne!(
        canonical_compiled_dialogue_fingerprint(&current),
        canonical_compiled_dialogue_fingerprint(&legacy)
    );
}

fn decode_valid() -> CompiledDialoguePayload {
    let bytes = rmp_serde::to_vec(&valid_wire_asset()).expect("test wire encodes");
    decode_compiled_dialogue_messagepack(&bytes)
        .expect("valid asset decodes")
        .into_payload()
}

fn assert_rejected(payload: CompiledDialoguePayload, expected: &str) {
    let dialogue = CompiledDialogue::new(payload);
    assert_eq!(
        recite_core::compiled::validate_compiled_dialogue(&dialogue).err(),
        encode_compiled_dialogue_messagepack(&dialogue).err(),
    );
    assert!(matches!(
        encode_compiled_dialogue_messagepack(&dialogue),
        Err(CompiledAssetEncodeError::InvalidDialogue(reason)) if reason.contains(expected)
    ));
    assert!(matches!(
        canonical_compiled_dialogue_fingerprint(&dialogue),
        Err(CompiledAssetEncodeError::InvalidDialogue(reason)) if reason.contains(expected)
    ));
}

#[test]
fn condition_depth_is_checked_at_every_compiled_asset_boundary() {
    use recite_core::compiled::MAX_COMPILED_CONDITION_DEPTH;
    for depth in [
        MAX_COMPILED_CONDITION_DEPTH,
        MAX_COMPILED_CONDITION_DEPTH + 1,
    ] {
        for requirement in [false, true] {
            let mut asset = decode_valid();
            let mut condition = CompiledConditionExpression::Call(CompiledConditionCall {
                function: "ready".to_owned(),
                args: Vec::new(),
            });
            for _ in 0..depth {
                condition = CompiledConditionExpression::Not(Box::new(condition));
            }
            if requirement {
                asset.choices.push(CompiledChoice {
                    id: ChoiceId::new("choice").expect("choice id"),
                    source_text: "Choose.".to_owned(),
                    authored_source_text: "Choose.".to_owned(),
                    interpolation_bindings: Vec::new(),
                    interpolation_mode: CompiledInterpolationMode::Current,
                    metadata: TableRange::new(MetadataIndex::new(0), 0),
                    availability_requirement: Some(condition),
                    availability_requirement_source_text: Some("ready()".to_owned()),
                    availability_reason_override: None,
                    target: CompiledDivertTarget::End,
                    echo: CompiledChoiceEcho::None,
                    source_map: SourceMapIndex::new(0),
                });
                asset.choice_lookup = ChoiceLookupTable::new(vec![ChoiceLookupEntry {
                    id: ChoiceId::new("choice").expect("choice id"),
                    index: ChoiceIndex::new(0),
                }])
                .expect("sorted lookup");
            } else {
                asset.statements[0].kind = CompiledStatementKind::If {
                    condition,
                    then_statements: TableRange::new(
                        recite_core::compiled::StatementIndex::new(0),
                        0,
                    ),
                    else_statements: TableRange::new(
                        recite_core::compiled::StatementIndex::new(0),
                        0,
                    ),
                };
            }
            if depth == MAX_COMPILED_CONDITION_DEPTH {
                let asset = CompiledDialogue::new(asset);
                let encoded = encode_compiled_dialogue_messagepack(&asset);
                let fingerprint = canonical_compiled_dialogue_fingerprint(&asset);
                assert!(encoded.is_ok(), "boundary must encode: {encoded:?}");
                assert!(fingerprint.is_ok());
                decode_compiled_dialogue_messagepack(&encoded.expect("boundary encoded"))
                    .expect("boundary decodes");
            } else {
                assert_rejected(asset, "condition depth exceeds");
            }
        }
    }
}

#[test]
fn statement_ranges_must_form_a_tree() {
    use recite_core::compiled::StatementIndex;
    let branch = |then_start, then_len| CompiledStatementKind::If {
        condition: CompiledConditionExpression::Call(CompiledConditionCall {
            function: "ready".to_owned(),
            args: Vec::new(),
        }),
        then_statements: TableRange::new(StatementIndex::new(then_start), then_len),
        else_statements: TableRange::new(StatementIndex::new(0), 0),
    };
    let end = CompiledStatement {
        kind: CompiledStatementKind::End,
        source_map: SourceMapIndex::new(0),
    };

    let mut nested = decode_valid();
    nested.statements[0].kind = branch(1, 1);
    nested.statements.push(end.clone());
    let nested = CompiledDialogue::new(nested);
    let bytes = encode_compiled_dialogue_messagepack(&nested).expect("a nested branch encodes");
    decode_compiled_dialogue_messagepack(&bytes).expect("a nested branch decodes");

    let mut cycle = decode_valid();
    cycle.statements[0].kind = branch(0, 1);
    assert_rejected(cycle, "does not follow it");

    let mut shared = decode_valid();
    shared.blocks[0].statements.len = 2;
    shared.statements[0].kind = branch(1, 1);
    shared.statements.push(end);
    assert_rejected(
        shared,
        "statement 1 belongs to more than one statement range",
    );
}
