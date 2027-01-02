use crate::ast::{EffectMode, InterpolationType};
use crate::compiled::{
    BlockIndex, BlockLookupEntry, BlockLookupTable, ChoiceIndex, ChoiceLookupEntry,
    ChoiceLookupTable, ChoiceRange, CompiledArgument, CompiledAssetHeader, CompiledAssetId,
    CompiledAvailabilityReason, CompiledAvailabilityReasonArgBinding,
    CompiledAvailabilityReasonArgValue, CompiledBlock, CompiledChoice, CompiledChoiceEcho,
    CompiledConditionAvailabilityReason, CompiledConditionCall, CompiledConditionExpression,
    CompiledDialoguePayload, CompiledDivertTarget, CompiledEffect, CompiledInterpolationBinding,
    CompiledInterpolationMode, CompiledLine, CompiledMatchArm, CompiledMatchPattern,
    CompiledMetadataEntry, CompiledSourceFile, CompiledSourceMapEntry, CompiledSpeaker,
    CompiledStatement, CompiledStatementKind, CompilerVersion, EffectIndex, LineIndex,
    LineLookupEntry, LineLookupTable, MatchArmIndex, MatchArmRange, MetadataIndex, MetadataRange,
    SchemaFingerprint, SourceFileIndex, SourceMapId, SourceMapIndex, SpeakerIndex, StatementIndex,
    StatementRange, canonical_source_fingerprint,
};
use crate::{ScalarValue, SourcePosition, SourceSpan, Value};

pub(in super::super) fn text_payload() -> CompiledDialoguePayload {
    let metadata = MetadataRange::new(MetadataIndex::new(0), 1);
    let empty_metadata = MetadataRange::new(MetadataIndex::new(1), 0);
    let first = SourceMapIndex::new(0);
    let second = SourceMapIndex::new(1);
    let path = "scenes/door.recite";
    let lines = vec![
        CompiledLine {
            id: "鍵".try_into().unwrap(),
            source_text: "{literal} One key".into(),
            authored_source_text: r"\{literal\} One key".into(),
            plural_source_text: Some("{count} keys".into()),
            authored_plural_source_text: Some("{count} keys".into()),
            interpolation_bindings: vec![CompiledInterpolationBinding {
                name: "count".into(),
                value: "keys".into(),
                value_type: InterpolationType::Integer,
            }],
            interpolation_mode: CompiledInterpolationMode::Current,
            speaker: Some(SpeakerIndex::new(0)),
            metadata,
            source_map: second,
        },
        CompiledLine {
            id: "  a  ".try_into().unwrap(),
            source_text: "legacy {".into(),
            authored_source_text: "legacy {".into(),
            plural_source_text: None,
            authored_plural_source_text: None,
            interpolation_bindings: vec![],
            interpolation_mode: CompiledInterpolationMode::Legacy,
            speaker: None,
            metadata: empty_metadata,
            source_map: first,
        },
    ];
    let mut choices = ["z", "b", "c"]
        .map(|id| CompiledChoice {
            id: id.try_into().unwrap(),
            source_text: "Open the door".into(),
            authored_source_text: "Open the door".into(),
            interpolation_bindings: vec![],
            interpolation_mode: CompiledInterpolationMode::Current,
            metadata: empty_metadata,
            availability_requirement: None,
            availability_requirement_source_text: None,
            availability_reason_override: None,
            target: CompiledDivertTarget::End,
            echo: CompiledChoiceEcho::None,
            source_map: first,
        })
        .to_vec();
    choices[0].availability_requirement = Some(CompiledConditionExpression::Call(call("has_key")));
    choices[0].availability_requirement_source_text = Some(String::new());
    choices[0].target = CompiledDivertTarget::Block(BlockIndex::new(0));
    choices[0].echo = CompiledChoiceEcho::ExplicitLine(lines[0].id.clone());
    choices[0].metadata = metadata;
    choices[0].source_map = second;
    choices[1].source_text = "Ask {guide}".into();
    choices[1].authored_source_text = "Ask {guide}".into();
    choices[1].interpolation_bindings = vec![CompiledInterpolationBinding {
        name: "guide".into(),
        value: "speaker".into(),
        value_type: InterpolationType::String,
    }];
    choices[1].availability_requirement_source_text = Some("show keys".into());
    choices[1].availability_reason_override = Some("missing".try_into().unwrap());
    choices[1].echo = CompiledChoiceEcho::SelectedText;
    choices[2].source_text = "Leave }".into();
    choices[2].authored_source_text = "Leave }".into();
    choices[2].interpolation_mode = CompiledInterpolationMode::Legacy;
    choices[2].availability_requirement =
        Some(CompiledConditionExpression::Call(call("can_leave")));

    CompiledDialoguePayload {
        header: CompiledAssetHeader::messagepack_v0(
            CompilerVersion::new("0.0.1").unwrap(),
            CompiledAssetId::new("door.recitec").unwrap(),
            SourceMapId::new("door.recitec.map").unwrap(),
            SchemaFingerprint::NoSchema,
        ),
        default_block: BlockIndex::new(0),
        sources: vec![CompiledSourceFile {
            path: path.into(),
            fingerprint: canonical_source_fingerprint("door"),
        }],
        blocks: vec![CompiledBlock {
            id: "door".try_into().unwrap(),
            source_file: SourceFileIndex::new(0),
            statements: StatementRange::new(StatementIndex::new(0), 0),
            metadata: empty_metadata,
            default_speaker: None,
            source_map: first,
        }],
        statements: vec![],
        match_arms: vec![],
        block_lookup: BlockLookupTable::new(vec![BlockLookupEntry {
            id: "door".try_into().unwrap(),
            index: BlockIndex::new(0),
        }])
        .unwrap(),
        line_lookup: LineLookupTable::new(
            [1, 0]
                .map(|i| LineLookupEntry {
                    id: lines[i].id.clone(),
                    index: LineIndex::new(u32::try_from(i).unwrap()),
                })
                .into(),
        )
        .unwrap(),
        choice_lookup: ChoiceLookupTable::new(
            [1, 2, 0]
                .map(|i| ChoiceLookupEntry {
                    id: choices[i].id.clone(),
                    index: ChoiceIndex::new(u32::try_from(i).unwrap()),
                })
                .into(),
        )
        .unwrap(),
        lines,
        choices,
        availability_reasons: vec![CompiledAvailabilityReason {
            id: "missing".try_into().unwrap(),
            template: "Find a key".into(),
        }],
        condition_availability_reasons: vec![],
        speakers: vec![CompiledSpeaker {
            id: "guide".try_into().unwrap(),
        }],
        metadata: vec![CompiledMetadataEntry {
            key: "scene".into(),
            value: ScalarValue::from("door").into(),
            source_map: Some(second),
        }],
        effects: vec![],
        source_maps: [1, 4]
            .map(|line| CompiledSourceMapEntry {
                source_file: SourceFileIndex::new(0),
                span: SourceSpan::new(
                    path,
                    SourcePosition::new(line, 1).unwrap(),
                    Some(SourcePosition::new(line, 12).unwrap()),
                ),
            })
            .into(),
    }
}

pub(in super::super) fn range(start: u32, len: u32) -> StatementRange {
    StatementRange::new(StatementIndex::new(start), len)
}

pub(in super::super) fn arms(start: u32, len: u32) -> MatchArmRange {
    MatchArmRange::new(MatchArmIndex::new(start), len)
}

pub(in super::super) fn call(name: &str) -> CompiledConditionCall {
    CompiledConditionCall {
        function: name.into(),
        args: vec![],
    }
}

pub(in super::super) fn statement(kind: CompiledStatementKind) -> CompiledStatement {
    CompiledStatement {
        kind,
        source_map: SourceMapIndex::new(0),
    }
}

pub(in super::super) fn matched(range: MatchArmRange) -> CompiledStatementKind {
    CompiledStatementKind::Match {
        scrutinee: call("match_state"),
        arms: range,
    }
}

pub(in super::super) fn arm(
    pattern: CompiledMatchPattern,
    statements: StatementRange,
) -> CompiledMatchArm {
    CompiledMatchArm {
        pattern,
        statements,
        source_map: SourceMapIndex::new(1),
    }
}

pub(in super::super) fn statement_payload() -> CompiledDialoguePayload {
    use CompiledStatementKind::{Divert, Effect, End, If, Line, Prompt};

    let mut payload = text_payload();
    payload.blocks[0].statements = range(0, 4);
    payload.effects.push(CompiledEffect {
        id: "tap".try_into().unwrap(),
        mode: EffectMode::Deferred,
        function: "tap".into(),
        args: vec![],
        source_map: SourceMapIndex::new(0),
    });
    payload.statements = [
        If {
            condition: CompiledConditionExpression::Call(call("is_open")),
            then_statements: range(4, 1),
            else_statements: range(5, 1),
        },
        matched(arms(0, 3)),
        Prompt {
            line: Some(LineIndex::new(1)),
            choices: ChoiceRange::new(ChoiceIndex::new(1), 2),
        },
        Divert(CompiledDivertTarget::Block(BlockIndex::new(0))),
        Line(LineIndex::new(0)),
        Effect(EffectIndex::new(0)),
        Divert(CompiledDivertTarget::End),
        End,
        Prompt {
            line: None,
            choices: ChoiceRange::new(ChoiceIndex::new(0), 1),
        },
        If {
            condition: CompiledConditionExpression::Call(call("can_leave")),
            then_statements: range(11, 1),
            else_statements: range(0, 0),
        },
        matched(arms(3, 1)),
        End,
        End,
    ]
    .map(statement)
    .into();
    payload.match_arms = [
        arm(CompiledMatchPattern::Variant("鍵".into()), range(6, 1)),
        arm(CompiledMatchPattern::Wildcard, range(7, 1)),
        arm(CompiledMatchPattern::Variant(String::new()), range(0, 0)),
        arm(CompiledMatchPattern::Wildcard, range(12, 1)),
        arm(
            CompiledMatchPattern::Variant(" orphan ".into()),
            range(0, 2),
        ),
    ]
    .into();
    payload
}

pub(in super::super) fn all_tables() -> CompiledDialoguePayload {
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

pub(in super::super) fn repeated_rows(count: usize) -> CompiledDialoguePayload {
    let mut payload = all_tables();
    let span = payload.source_maps[1].clone();
    payload.source_maps.resize(count, span);
    let mapping = payload.condition_availability_reasons[0].clone();
    for ordinal in 1..count {
        let mut mapping = mapping.clone();
        mapping.function = format!("has_key_{ordinal}");
        payload.condition_availability_reasons.push(mapping);
    }
    payload
}

pub(in super::super) fn string_bytes(value: &str) -> usize {
    rmp_serde::to_vec(value).unwrap().len()
}
