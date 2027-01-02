use super::{
    TableRows, range_to_u32,
    tags::{MsgArgument, MsgEffectMode, MsgScalarValue, MsgSourceSpan, owned_value},
};
use crate::{
    compiled::ChoiceIndex, compiled::MatchArmIndex, compiled::MetadataIndex,
    compiled::SourceMapIndex, compiled::StatementIndex, compiled::TableRange,
};
use serde::ser::SerializeTuple;
use serde::{Serialize, Serializer};

#[derive(Serialize)]
pub(in crate::compiled) struct MsgAvailabilityReason<'a>(
    pub(in crate::compiled) &'a str,
    pub(in crate::compiled) &'a str,
);

impl<'a> From<&'a crate::compiled::CompiledAvailabilityReason> for MsgAvailabilityReason<'a> {
    fn from(reason: &'a crate::compiled::CompiledAvailabilityReason) -> Self {
        Self(reason.id.as_str(), reason.template.as_str())
    }
}

#[derive(Serialize)]
pub(in crate::compiled) struct MsgConditionAvailabilityReason<'a, B>(
    pub(in crate::compiled) &'a str,
    pub(in crate::compiled) &'a str,
    pub(in crate::compiled) B,
);

pub(in crate::compiled) fn owned_mapping(
    mapping: &crate::compiled::CompiledConditionAvailabilityReason,
) -> impl Serialize + '_ {
    MsgConditionAvailabilityReason(
        mapping.function.as_str(),
        mapping.reason.as_str(),
        TableRows(mapping.args.iter().map(|binding| {
            use crate::compiled::CompiledAvailabilityReasonArgValue;
            let value = match &binding.value {
                CompiledAvailabilityReasonArgValue::ConditionArg(value) => {
                    MsgAvailabilityReasonArgValue::ConditionArg(*value)
                }
                CompiledAvailabilityReasonArgValue::Literal(value) => {
                    MsgAvailabilityReasonArgValue::Literal(value.into())
                }
            };
            MsgAvailabilityReasonArgBinding(&binding.name, value)
        })),
    )
}

#[derive(Serialize)]
pub(in crate::compiled) struct MsgAvailabilityReasonArgBinding<'a>(
    pub(in crate::compiled) &'a str,
    pub(in crate::compiled) MsgAvailabilityReasonArgValue<'a>,
);

pub(in crate::compiled) enum MsgAvailabilityReasonArgValue<'a> {
    ConditionArg(u32),
    Literal(MsgScalarValue<'a>),
}

impl Serialize for MsgAvailabilityReasonArgValue<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut tuple =
            serializer.serialize_tuple(crate::compiled::V0_TAGGED_VALUE_FIELDS as usize)?;
        match self {
            Self::ConditionArg(value) => {
                tuple.serialize_element("ConditionArg")?;
                tuple.serialize_element(value)?;
            }
            Self::Literal(value) => match value {
                MsgScalarValue::String(value) => {
                    tuple.serialize_element("LiteralString")?;
                    tuple.serialize_element(value)?;
                }
                MsgScalarValue::Integer(value) => {
                    tuple.serialize_element("LiteralInt")?;
                    tuple.serialize_element(value)?;
                }
                MsgScalarValue::Float(value) => {
                    tuple.serialize_element("LiteralFloat")?;
                    tuple.serialize_element(value)?;
                }
                MsgScalarValue::Boolean(value) => {
                    tuple.serialize_element("LiteralBool")?;
                    tuple.serialize_element(value)?;
                }
            },
        }
        tuple.end()
    }
}

pub(in crate::compiled) struct MsgSpeaker<'a>(pub(in crate::compiled) &'a str);

impl<'a> From<&'a crate::compiled::CompiledSpeaker> for MsgSpeaker<'a> {
    fn from(speaker: &'a crate::compiled::CompiledSpeaker) -> Self {
        Self(speaker.id.as_str())
    }
}

impl Serialize for MsgSpeaker<'_> {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        let mut tuple = serializer.serialize_tuple(crate::compiled::V0_SPEAKER_FIELDS as usize)?;
        tuple.serialize_element(&self.0)?;
        tuple.end()
    }
}

#[derive(Serialize)]
pub(in crate::compiled) struct MsgMetadataEntry<'a, V>(
    pub(in crate::compiled) &'a str,
    pub(in crate::compiled) V,
    pub(in crate::compiled) Option<u32>,
);

pub(in crate::compiled) fn owned_metadata(
    entry: &crate::compiled::CompiledMetadataEntry,
) -> impl Serialize + '_ {
    MsgMetadataEntry(
        entry.key.as_str(),
        owned_value(&entry.value),
        entry.source_map.map(SourceMapIndex::as_u32),
    )
}

#[derive(Serialize)]
pub(in crate::compiled) struct MsgEffect<'a, A>(
    pub(in crate::compiled) &'a str,
    pub(in crate::compiled) MsgEffectMode,
    pub(in crate::compiled) &'a str,
    pub(in crate::compiled) A,
    pub(in crate::compiled) u32,
);

pub(in crate::compiled) fn owned_effect(
    effect: &crate::compiled::CompiledEffect,
) -> impl Serialize + '_ {
    MsgEffect(
        effect.id.as_str(),
        MsgEffectMode(effect.mode),
        effect.function.as_str(),
        TableRows(effect.args.iter().map(MsgArgument::from)),
        effect.source_map.as_u32(),
    )
}

#[derive(Serialize)]
pub(in crate::compiled) struct MsgSourceMapEntry<'a>(
    pub(in crate::compiled) u32,
    pub(in crate::compiled) MsgSourceSpan<'a>,
);

impl<'a> From<&'a crate::compiled::CompiledSourceMapEntry> for MsgSourceMapEntry<'a> {
    fn from(entry: &'a crate::compiled::CompiledSourceMapEntry) -> Self {
        Self(
            entry.source_file.as_u32(),
            MsgSourceSpan(&entry.span.file, entry.span.start, entry.span.end),
        )
    }
}

#[derive(Serialize)]
pub(in crate::compiled) struct MsgLookupEntry<'a>(
    pub(in crate::compiled) &'a str,
    pub(in crate::compiled) u32,
);

#[derive(Serialize)]
pub(in crate::compiled) struct MsgRange(pub(in crate::compiled) u32, pub(in crate::compiled) u32);

pub(in crate::compiled) fn statement_range(range: TableRange<StatementIndex>) -> MsgRange {
    let (start, len) = range_to_u32(range, StatementIndex::as_u32);
    MsgRange(start, len)
}

pub(in crate::compiled) fn match_arm_range(range: TableRange<MatchArmIndex>) -> MsgRange {
    let (start, len) = range_to_u32(range, MatchArmIndex::as_u32);
    MsgRange(start, len)
}

pub(in crate::compiled) fn choice_range(range: TableRange<ChoiceIndex>) -> MsgRange {
    let (start, len) = range_to_u32(range, ChoiceIndex::as_u32);
    MsgRange(start, len)
}

pub(in crate::compiled) fn metadata_range(range: TableRange<MetadataIndex>) -> MsgRange {
    let (start, len) = range_to_u32(range, MetadataIndex::as_u32);
    MsgRange(start, len)
}
