#![cfg(test)]

use recite_core::compiled::{
    BlockIndex, COMPILED_ASSET_FORMAT_VERSION_V0, COMPILER_COMPATIBILITY_VERSION_V0,
    CompiledAssetDecodeError, CompiledAssetEncodeError, CompiledDialogue,
    canonical_compiled_dialogue_fingerprint, encode_compiled_dialogue_messagepack, messagepack_u16,
};

mod support;
use super::decode_compiled_dialogue_messagepack;
use support::*;
#[path = "tests/encode_validation/tests.rs"]
mod encode_validation;
#[path = "tests/interpolation/tests.rs"]
mod interpolation;
#[path = "tests/lookups/tests.rs"]
mod lookups;
#[path = "tests/row_shapes/tests.rs"]
mod row_shapes;
#[path = "tests/shape/tests.rs"]
mod shape;
#[path = "tests/validation/tests.rs"]
mod validation;

#[test]
fn decode_rejects_unexpected_top_level_array_length() {
    let bytes = rmp_serde::to_vec(&(valid_header(), 0_u32)).expect("test wire encodes");

    let error = decode_compiled_dialogue_messagepack(&bytes).expect_err("arity is rejected");

    assert!(matches!(error, CompiledAssetDecodeError::MalformedAsset(_)));
}

#[test]
fn version_probe_accepts_wider_integer_markers_and_rejects_truncation() {
    let mut offset = 0;
    assert_eq!(messagepack_u16(&[0xce, 0, 0, 0, 1], &mut offset), Some(1));
    assert_eq!(offset, 5);

    let mut offset = 0;
    assert_eq!(
        messagepack_u16(&[0xcf, 0, 0, 0, 0, 0, 0, 0, 1], &mut offset),
        Some(1)
    );
    assert_eq!(offset, 9);

    let mut offset = 0;
    assert_eq!(messagepack_u16(&[0xce, 0, 1, 0, 0], &mut offset), None);

    let mut offset = 0;
    assert_eq!(
        messagepack_u16(&[0xcf, 0, 0, 0, 0, 0, 1, 0, 0], &mut offset),
        None
    );

    let mut offset = 0;
    assert_eq!(messagepack_u16(&[0xce, 0, 0], &mut offset), None);
}

#[test]
fn version_probe_reports_unsupported_wider_encoded_versions_before_body_decode() {
    for marker in [vec![0xce, 0, 0, 0, 1], vec![0xcf, 0, 0, 0, 0, 0, 0, 0, 1]] {
        let mut bytes = vec![0x92, 0x98];
        bytes.extend(marker);
        bytes.extend([0xcd, 0, 0]);

        assert_eq!(
            decode_compiled_dialogue_messagepack(&bytes),
            Err(CompiledAssetDecodeError::UnsupportedFormat {
                format_version: 1,
                compiler_compatibility_version: 0,
            })
        );
    }
}

#[test]
fn encode_rejects_unsupported_headers_and_invalid_dialogues() {
    let bytes = rmp_serde::to_vec(&valid_wire_asset()).expect("test wire encodes");
    let mut unsupported = decode_compiled_dialogue_messagepack(&bytes)
        .expect("valid asset decodes")
        .into_payload();
    unsupported.header.format_version = COMPILED_ASSET_FORMAT_VERSION_V0 + 1;
    assert!(matches!(
        encode_compiled_dialogue_messagepack(&CompiledDialogue::new(unsupported.clone())),
        Err(CompiledAssetEncodeError::UnsupportedFormat {
            format_version,
            compiler_compatibility_version
        }) if format_version == COMPILED_ASSET_FORMAT_VERSION_V0 + 1
            && compiler_compatibility_version == COMPILER_COMPATIBILITY_VERSION_V0
    ));

    unsupported.header.format_version = COMPILED_ASSET_FORMAT_VERSION_V0;
    unsupported.header.compiler_compatibility_version = COMPILER_COMPATIBILITY_VERSION_V0 + 1;
    assert!(matches!(
        encode_compiled_dialogue_messagepack(&CompiledDialogue::new(unsupported)),
        Err(CompiledAssetEncodeError::UnsupportedFormat {
            format_version,
            compiler_compatibility_version
        }) if format_version == COMPILED_ASSET_FORMAT_VERSION_V0
            && compiler_compatibility_version == COMPILER_COMPATIBILITY_VERSION_V0 + 1
    ));

    let mut invalid = decode_compiled_dialogue_messagepack(&bytes)
        .expect("valid asset decodes")
        .into_payload();
    invalid.default_block = BlockIndex::new(1);
    let invalid = CompiledDialogue::new(invalid);
    assert!(matches!(
        encode_compiled_dialogue_messagepack(&invalid),
        Err(CompiledAssetEncodeError::InvalidDialogue(reason))
            if reason.contains("default block")
    ));
    assert!(matches!(
        canonical_compiled_dialogue_fingerprint(&invalid),
        Err(CompiledAssetEncodeError::InvalidDialogue(reason))
            if reason.contains("default block")
    ));
}

#[test]
fn decode_rejects_unknown_wire_tags() {
    let mut asset = valid_wire_asset();
    asset.header.primary_encoding = Tagged::nil(99);
    assert_malformed_asset_contains(&asset, "unknown asset encoding tag 99");

    let mut asset = valid_wire_asset();
    asset.header.inspection_encoding = Tagged::nil(99);
    assert_malformed_asset_contains(&asset, "unknown inspection encoding tag 99");

    let mut asset = valid_wire_asset();
    asset.header.schema_fingerprint = Tagged::nil(99);
    assert_malformed_asset_contains(&asset, "unknown schema fingerprint tag 99");

    let mut asset = valid_wire_asset();
    asset.statements[0].kind = WireStatementKind::Unknown(99);
    assert_malformed_asset_contains(&asset, "unknown statement kind tag 99");

    let mut asset = valid_wire_asset();
    asset.statements[0].kind = WireStatementKind::Prompt {
        line: None,
        choices: WireRange(0, 1),
    };
    asset.choices.push(WireChoice {
        id: "ask",
        source_text: "Ask?",
        metadata: WireRange(0, 0),
        availability_requirement: None,
        availability_requirement_source_text: None,
        availability_reason_override: None,
        target: Tagged::nil(99),
        echo: Tagged::nil(recite_core::compiled::V0_CHOICE_ECHO_TAG_NONE),
        source_map: 0,
    });
    asset.availability_reasons.push(WireAvailabilityReason {
        id: "innkeeper_trust_hint",
        template: "Need more trust.",
    });
    asset.choice_lookup.push(WireLookupEntry {
        id: "ask",
        index: 0,
    });
    assert_malformed_asset_contains(&asset, "unknown divert target tag 99");

    let mut asset = valid_wire_asset();
    asset.statements[0].kind = WireStatementKind::Prompt {
        line: None,
        choices: WireRange(0, 1),
    };
    asset.choices.push(WireChoice {
        id: "ask",
        source_text: "Ask?",
        metadata: WireRange(0, 0),
        availability_requirement: None,
        availability_requirement_source_text: None,
        availability_reason_override: None,
        target: Tagged::nil(recite_core::compiled::V0_DIVERT_TARGET_TAG_END),
        echo: Tagged::nil(99),
        source_map: 0,
    });
    asset.choice_lookup.push(WireLookupEntry {
        id: "ask",
        index: 0,
    });
    assert_malformed_asset_contains(&asset, "unknown choice echo tag 99");

    let mut asset = valid_wire_asset();
    asset.effects.push(WireEffect {
        id: "effect:dialogue/main.recite:1:1",
        mode: Tagged::nil(99),
        function: "advance_thread",
        args: Vec::new(),
        source_map: 0,
    });
    assert_malformed_asset_contains(&asset, "unknown effect mode tag 99");

    let mut asset = valid_wire_asset();
    asset.statements[0].kind = WireStatementKind::Prompt {
        line: None,
        choices: WireRange(0, 1),
    };
    asset.choices.push(WireChoice {
        id: "ask",
        source_text: "Ask?",
        metadata: WireRange(0, 0),
        availability_requirement: Some(WireConditionExpression::Unknown(99)),
        availability_requirement_source_text: None,
        availability_reason_override: None,
        target: Tagged::nil(recite_core::compiled::V0_DIVERT_TARGET_TAG_END),
        echo: Tagged::nil(recite_core::compiled::V0_CHOICE_ECHO_TAG_NONE),
        source_map: 0,
    });
    asset.availability_reasons.push(WireAvailabilityReason {
        id: "innkeeper_trust_hint",
        template: "Need more trust.",
    });
    asset.choice_lookup.push(WireLookupEntry {
        id: "ask",
        index: 0,
    });
    assert_malformed_asset_contains(&asset, "unknown condition expression tag 99");

    let mut asset = valid_wire_asset();
    asset.effects.push(WireEffect {
        id: "effect:dialogue/main.recite:1:1",
        mode: Tagged::nil(recite_core::compiled::V0_EFFECT_MODE_TAG_DEFERRED),
        function: "advance_thread",
        args: vec![Tagged::nil(99)],
        source_map: 0,
    });
    assert_malformed_asset_contains(&asset, "unknown argument tag 99");

    let mut asset = valid_wire_asset();
    asset.metadata.push(WireMetadataEntry {
        key: "score",
        value: Tagged::nil(99),
        source_map: None,
    });
    assert_malformed_asset_contains(&asset, "unknown value tag 99");

    let mut asset = valid_wire_asset();
    asset.metadata.push(WireMetadataEntry {
        key: "score",
        value: Tagged::payload(
            recite_core::compiled::V0_VALUE_TAG_SCALAR,
            Tagged::payload(99, 1.0),
        ),
        source_map: None,
    });
    assert_malformed_asset_contains(&asset, "unknown scalar value tag 99");
}

#[test]
fn decode_rejects_invalid_availability_reason_references_and_duplicates() {
    let mut missing_override = valid_wire_asset();
    missing_override.statements[0].kind = WireStatementKind::Prompt {
        line: None,
        choices: WireRange(0, 1),
    };
    missing_override.choices.push(WireChoice {
        id: "ask",
        source_text: "Ask?",
        metadata: WireRange(0, 0),
        availability_requirement: None,
        availability_requirement_source_text: None,
        availability_reason_override: Some("missing_reason"),
        target: Tagged::nil(recite_core::compiled::V0_DIVERT_TARGET_TAG_END),
        echo: Tagged::nil(recite_core::compiled::V0_CHOICE_ECHO_TAG_NONE),
        source_map: 0,
    });
    missing_override.choice_lookup.push(WireLookupEntry {
        id: "ask",
        index: 0,
    });
    assert_malformed_asset_contains(
        &missing_override,
        "choice availability reason override references unknown availability reason `missing_reason`",
    );

    let mut missing_mapping_reason = valid_wire_asset();
    missing_mapping_reason
        .condition_availability_reasons
        .push(WireConditionAvailabilityReason {
            function: "trust_gte",
            reason: "missing_reason",
            args: Vec::new(),
        });
    assert_malformed_asset_contains(
        &missing_mapping_reason,
        "condition availability reason mapping references unknown availability reason `missing_reason`",
    );

    let mut duplicate_reason = valid_wire_asset();
    duplicate_reason
        .availability_reasons
        .push(WireAvailabilityReason {
            id: "trust_hint",
            template: "Need trust.",
        });
    duplicate_reason
        .availability_reasons
        .push(WireAvailabilityReason {
            id: "trust_hint",
            template: "Still need trust.",
        });
    assert_malformed_asset_contains(
        &duplicate_reason,
        "availability reason id `trust_hint` appears more than once",
    );

    let mut duplicate_mapping = valid_wire_asset();
    duplicate_mapping
        .availability_reasons
        .push(WireAvailabilityReason {
            id: "trust_hint",
            template: "Need trust.",
        });
    duplicate_mapping
        .condition_availability_reasons
        .push(WireConditionAvailabilityReason {
            function: "trust_gte",
            reason: "trust_hint",
            args: Vec::new(),
        });
    duplicate_mapping
        .condition_availability_reasons
        .push(WireConditionAvailabilityReason {
            function: "trust_gte",
            reason: "trust_hint",
            args: Vec::new(),
        });
    assert_malformed_asset_contains(
        &duplicate_mapping,
        "condition availability reason function `trust_gte` appears more than once",
    );
}

#[test]
fn released_import_keeps_canonical_bytes_and_matches_the_flat_fixture() {
    let released = include_bytes!("../../../../../../tests/support/literal_brackets_0_3_1.recitec");
    let expected =
        include_bytes!("../../../../../../tests/support/literal_brackets_0_3_1.flat.recitec");
    let dialogue = decode_compiled_dialogue_messagepack(released).unwrap();
    assert_eq!(
        encode_compiled_dialogue_messagepack(&dialogue).unwrap(),
        released
    );
    let (flat, fingerprint) =
        super::convert(released, |view| view.content_fingerprint().clone()).unwrap();
    assert_eq!(flat, expected);
    assert_eq!(&fingerprint, dialogue.content_fingerprint().unwrap());
}

#[test]
fn import_preserves_shared_empty_match_arms_and_checks_unowned_arms() {
    use recite_core::compiled::{
        CompiledConditionCall, CompiledMatchArm, CompiledMatchPattern, CompiledStatement,
        CompiledStatementKind, FlatDialogue, MatchArmIndex, MatchArmRange, SourceMapIndex,
        StatementIndex, StatementRange,
    };
    use serde_value::Value;

    let bytes = rmp_serde::to_vec(&valid_wire_asset()).unwrap();
    let mut payload = decode_compiled_dialogue_messagepack(&bytes)
        .unwrap()
        .into_payload();
    let source_map = SourceMapIndex::new(0);
    let matched = CompiledStatement {
        kind: CompiledStatementKind::Match {
            scrutinee: CompiledConditionCall {
                function: "pick".to_owned(),
                args: vec![],
            },
            arms: MatchArmRange::new(MatchArmIndex::new(0), 1),
        },
        source_map,
    };
    payload.statements.insert(0, matched.clone());
    payload.statements.insert(1, matched);
    payload.blocks[0].statements.len = 3;
    payload.match_arms = vec![
        CompiledMatchArm {
            pattern: CompiledMatchPattern::Variant(String::new()),
            statements: StatementRange::new(StatementIndex::new(0), 0),
            source_map,
        },
        CompiledMatchArm {
            pattern: CompiledMatchPattern::Wildcard,
            statements: StatementRange::new(StatementIndex::new(3), 0),
            source_map,
        },
    ];
    let original = CompiledDialogue::prepare(payload).unwrap();
    let canonical = encode_compiled_dialogue_messagepack(&original).unwrap();
    let (flat, ()) = super::convert(&canonical, |_| ()).unwrap();
    let view = FlatDialogue::read(&flat).unwrap();
    assert_eq!(view.materialize_dialogue().unwrap(), original);
    assert_eq!(
        view.content_fingerprint(),
        original.content_fingerprint().unwrap()
    );

    for (field, value, message) in [
        (
            1,
            Value::Seq(vec![Value::U32(4), Value::U32(0)]),
            "match arm statements",
        ),
        (2, Value::U32(99), "match arm source map"),
    ] {
        let mut tables: Vec<Value> = rmp_serde::from_slice(&canonical).unwrap();
        let Value::Seq(arms) = &mut tables[5] else {
            panic!("expected arm table")
        };
        let Value::Seq(unowned) = &mut arms[1] else {
            panic!("expected arm tuple")
        };
        unowned[field] = value;
        let malformed = rmp_serde::to_vec(&tables).unwrap();
        assert!(matches!(
            decode_compiled_dialogue_messagepack(&malformed),
            Err(CompiledAssetDecodeError::MalformedAsset(reason)) if reason.contains(message)
        ));
    }
}
