use super::{range_to_u32, tags::MsgScalarValue};
use crate::{
    compiled::ChoiceIndex, compiled::MatchArmIndex, compiled::MetadataIndex,
    compiled::StatementIndex, compiled::TableRange,
};
use serde::ser::SerializeTuple;
use serde::{Serialize, Serializer};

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
