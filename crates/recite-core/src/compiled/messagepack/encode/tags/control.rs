use super::super::tables::{MsgRange, choice_range, match_arm_range, statement_range};
use super::values::{OwnedCall, OwnedExpression};
use super::{
    MsgAssetEncoding, MsgDivertTarget, MsgEffectMode, MsgFingerprint, MsgInspectionEncoding,
    MsgSchemaFingerprint,
};
use crate::{
    ast::EffectMode,
    compiled::{
        CompiledAssetEncoding, CompiledChoiceEcho, CompiledDivertTarget,
        CompiledInspectionEncoding, CompiledMatchPattern, CompiledStatementKind,
        ContentFingerprint, EffectIndex, LineIndex, SchemaFingerprint,
    },
};
use serde::{Serialize, ser::SerializeTuple};

pub(in crate::compiled) enum MsgStatementKind<E, C> {
    Line(u32),
    Prompt(Option<u32>, MsgRange),
    Divert(MsgDivertTarget),
    If(E, MsgRange, MsgRange),
    Match(C, MsgRange),
    Effect(EffectIndex),
    End,
}

pub(in crate::compiled) enum MsgMatchPattern<'a> {
    Variant(&'a str),
    Wildcard,
}

pub(in crate::compiled) enum MsgChoiceEcho<'a> {
    None,
    SelectedText,
    ExplicitLine(&'a str),
}

impl<'a> From<&'a ContentFingerprint> for MsgFingerprint<'a> {
    fn from(value: &'a ContentFingerprint) -> Self {
        Self(value.algorithm().as_str(), value.digest().as_bytes())
    }
}

impl<'a> From<&'a SchemaFingerprint> for MsgSchemaFingerprint<'a> {
    fn from(value: &'a SchemaFingerprint) -> Self {
        Self(match value {
            SchemaFingerprint::NoSchema => None,
            SchemaFingerprint::Fingerprint(value) => Some(value.into()),
        })
    }
}

impl<'a> From<&'a CompiledStatementKind> for MsgStatementKind<OwnedExpression<'a>, OwnedCall<'a>> {
    fn from(kind: &'a CompiledStatementKind) -> Self {
        match kind {
            CompiledStatementKind::Line(index) => Self::Line(index.as_u32()),
            CompiledStatementKind::Prompt { line, choices } => {
                Self::Prompt(line.map(LineIndex::as_u32), choice_range(*choices))
            }
            CompiledStatementKind::Divert(target) => Self::Divert(MsgDivertTarget(target.clone())),
            CompiledStatementKind::If {
                condition,
                then_statements,
                else_statements,
            } => Self::If(
                OwnedExpression(condition),
                statement_range(*then_statements),
                statement_range(*else_statements),
            ),
            CompiledStatementKind::Match { scrutinee, arms } => {
                Self::Match(OwnedCall(scrutinee), match_arm_range(*arms))
            }
            CompiledStatementKind::Effect(index) => Self::Effect(*index),
            CompiledStatementKind::End => Self::End,
        }
    }
}

impl<'a> From<&'a CompiledMatchPattern> for MsgMatchPattern<'a> {
    fn from(value: &'a CompiledMatchPattern) -> Self {
        match value {
            CompiledMatchPattern::Variant(value) => Self::Variant(value),
            CompiledMatchPattern::Wildcard => Self::Wildcard,
        }
    }
}

impl<'a> From<&'a CompiledChoiceEcho> for MsgChoiceEcho<'a> {
    fn from(value: &'a CompiledChoiceEcho) -> Self {
        match value {
            CompiledChoiceEcho::None => Self::None,
            CompiledChoiceEcho::SelectedText => Self::SelectedText,
            CompiledChoiceEcho::ExplicitLine(id) => Self::ExplicitLine(id.as_str()),
        }
    }
}

impl Serialize for MsgAssetEncoding {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        match self.0 {
            CompiledAssetEncoding::MessagePack => serialize_tagged!(
                serializer,
                crate::compiled::V0_ASSET_ENCODING_MESSAGEPACK,
                Option::<u8>::None
            ),
        }
    }
}

impl Serialize for MsgInspectionEncoding {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        match self.0 {
            CompiledInspectionEncoding::CompactJson => serialize_tagged!(
                serializer,
                crate::compiled::V0_INSPECTION_ENCODING_COMPACT_JSON,
                Option::<u8>::None
            ),
        }
    }
}

impl Serialize for MsgSchemaFingerprint<'_> {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        match self.0 {
            Some(ref fingerprint) => serialize_tagged!(
                serializer,
                crate::compiled::V0_SCHEMA_FINGERPRINT_TAG_FINGERPRINT,
                fingerprint
            ),
            None => serialize_tagged!(
                serializer,
                crate::compiled::V0_SCHEMA_FINGERPRINT_TAG_NO_SCHEMA,
                Option::<u8>::None
            ),
        }
    }
}

impl Serialize for MsgFingerprint<'_> {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        let mut tuple =
            serializer.serialize_tuple(crate::compiled::V0_FINGERPRINT_FIELDS as usize)?;
        tuple.serialize_element(self.0)?;
        tuple.serialize_element(serde_bytes::Bytes::new(self.1))?;
        tuple.end()
    }
}

impl<E: Serialize, C: Serialize> Serialize for MsgStatementKind<E, C> {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use crate::compiled::*;
        match self {
            Self::Line(line) => serialize_tagged!(serializer, V0_STATEMENT_TAG_LINE, line),
            Self::Prompt(line, choices) => {
                serialize_tagged!(serializer, V0_STATEMENT_TAG_PROMPT, (line, choices))
            }
            Self::Divert(target) => serialize_tagged!(serializer, V0_STATEMENT_TAG_DIVERT, target),
            Self::If(root, yes, no) => {
                serialize_tagged!(serializer, V0_STATEMENT_TAG_IF, (root, yes, no))
            }
            Self::Match(call, arms) => {
                serialize_tagged!(serializer, V0_STATEMENT_TAG_MATCH, (call, arms))
            }
            Self::Effect(effect) => {
                serialize_tagged!(serializer, V0_STATEMENT_TAG_EFFECT, effect.as_u32())
            }
            Self::End => serialize_tagged!(serializer, V0_STATEMENT_TAG_END, Option::<u8>::None),
        }
    }
}

impl Serialize for MsgMatchPattern<'_> {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        match self {
            Self::Variant(value) => {
                serialize_tagged!(
                    serializer,
                    crate::compiled::V0_MATCH_PATTERN_TAG_VARIANT,
                    value
                )
            }
            Self::Wildcard => serialize_tagged!(
                serializer,
                crate::compiled::V0_MATCH_PATTERN_TAG_WILDCARD,
                Option::<u8>::None
            ),
        }
    }
}

impl Serialize for MsgDivertTarget {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        match self.0 {
            CompiledDivertTarget::Block(index) => serialize_tagged!(
                serializer,
                crate::compiled::V0_DIVERT_TARGET_TAG_BLOCK,
                index.as_u32()
            ),
            CompiledDivertTarget::End => serialize_tagged!(
                serializer,
                crate::compiled::V0_DIVERT_TARGET_TAG_END,
                Option::<u8>::None
            ),
        }
    }
}

impl Serialize for MsgChoiceEcho<'_> {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        match self {
            Self::None => serialize_tagged!(
                serializer,
                crate::compiled::V0_CHOICE_ECHO_TAG_NONE,
                Option::<u8>::None
            ),
            Self::SelectedText => serialize_tagged!(
                serializer,
                crate::compiled::V0_CHOICE_ECHO_TAG_SELECTED_TEXT,
                Option::<u8>::None
            ),
            Self::ExplicitLine(line_id) => serialize_tagged!(
                serializer,
                crate::compiled::V0_CHOICE_ECHO_TAG_EXPLICIT_LINE,
                line_id
            ),
        }
    }
}

impl Serialize for MsgEffectMode {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        match self.0 {
            EffectMode::Deferred => serialize_tagged!(
                serializer,
                crate::compiled::V0_EFFECT_MODE_TAG_DEFERRED,
                Option::<u8>::None
            ),
            EffectMode::Immediate => serialize_tagged!(
                serializer,
                crate::compiled::V0_EFFECT_MODE_TAG_IMMEDIATE,
                Option::<u8>::None
            ),
            EffectMode::Blocking => serialize_tagged!(
                serializer,
                crate::compiled::V0_EFFECT_MODE_TAG_BLOCKING,
                Option::<u8>::None
            ),
        }
    }
}
