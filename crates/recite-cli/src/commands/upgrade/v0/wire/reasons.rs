use super::{CompiledAssetDecodeError, collect};
use recite_core::compiled::{
    CompiledAvailabilityReason, CompiledAvailabilityReasonArgBinding,
    CompiledAvailabilityReasonArgValue, CompiledConditionAvailabilityReason,
    V0_TAGGED_VALUE_FIELDS,
};
use recite_core::{AvailabilityReasonId, ScalarValue};
use serde::Deserialize;
use serde::de::{SeqAccess, Visitor};

#[derive(Deserialize)]
pub(super) struct MsgAvailabilityReason(String, String);

impl TryFrom<MsgAvailabilityReason> for CompiledAvailabilityReason {
    type Error = CompiledAssetDecodeError;

    fn try_from(value: MsgAvailabilityReason) -> Result<Self, Self::Error> {
        Ok(Self {
            id: AvailabilityReasonId::new(value.0)?,
            template: value.1,
        })
    }
}

#[derive(Deserialize)]
pub(super) struct MsgConditionAvailabilityReason(
    String,
    String,
    Vec<MsgAvailabilityReasonArgBinding>,
);

impl TryFrom<MsgConditionAvailabilityReason> for CompiledConditionAvailabilityReason {
    type Error = CompiledAssetDecodeError;

    fn try_from(value: MsgConditionAvailabilityReason) -> Result<Self, Self::Error> {
        Ok(Self {
            function: value.0,
            reason: AvailabilityReasonId::new(value.1)?,
            args: collect(value.2)?,
        })
    }
}

#[derive(Deserialize)]
struct MsgAvailabilityReasonArgBinding(String, MsgAvailabilityReasonArgValueWrapper);

impl TryFrom<MsgAvailabilityReasonArgBinding> for CompiledAvailabilityReasonArgBinding {
    type Error = CompiledAssetDecodeError;

    fn try_from(value: MsgAvailabilityReasonArgBinding) -> Result<Self, Self::Error> {
        Ok(Self {
            name: value.0,
            value: value.1.0,
        })
    }
}

struct MsgAvailabilityReasonArgValueWrapper(CompiledAvailabilityReasonArgValue);

impl<'de> Deserialize<'de> for MsgAvailabilityReasonArgValueWrapper {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        deserializer.deserialize_tuple(
            V0_TAGGED_VALUE_FIELDS as usize,
            MsgAvailabilityReasonArgValueVisitor,
        )
    }
}

struct MsgAvailabilityReasonArgValueVisitor;

impl<'de> Visitor<'de> for MsgAvailabilityReasonArgValueVisitor {
    type Value = MsgAvailabilityReasonArgValueWrapper;

    fn expecting(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("availability reason argument value tuple")
    }

    fn visit_seq<A>(self, mut seq: A) -> Result<Self::Value, A::Error>
    where
        A: SeqAccess<'de>,
    {
        let tag = seq
            .next_element::<String>()?
            .ok_or_else(|| serde::de::Error::invalid_length(0, &self))?;
        match tag.as_str() {
            "ConditionArg" => {
                let value = seq
                    .next_element::<u32>()?
                    .ok_or_else(|| serde::de::Error::invalid_length(1, &self))?;
                Ok(MsgAvailabilityReasonArgValueWrapper(
                    CompiledAvailabilityReasonArgValue::ConditionArg(value),
                ))
            }
            "LiteralString" => Ok(MsgAvailabilityReasonArgValueWrapper(
                CompiledAvailabilityReasonArgValue::Literal(ScalarValue::String(
                    seq.next_element::<String>()?
                        .ok_or_else(|| serde::de::Error::invalid_length(1, &self))?,
                )),
            )),
            "LiteralInt" => Ok(MsgAvailabilityReasonArgValueWrapper(
                CompiledAvailabilityReasonArgValue::Literal(ScalarValue::Integer(
                    seq.next_element::<i64>()?
                        .ok_or_else(|| serde::de::Error::invalid_length(1, &self))?,
                )),
            )),
            "LiteralFloat" => {
                let value = seq
                    .next_element::<f64>()?
                    .ok_or_else(|| serde::de::Error::invalid_length(1, &self))?;
                Ok(MsgAvailabilityReasonArgValueWrapper(
                    CompiledAvailabilityReasonArgValue::Literal(ScalarValue::Float(value)),
                ))
            }
            "LiteralBool" => Ok(MsgAvailabilityReasonArgValueWrapper(
                CompiledAvailabilityReasonArgValue::Literal(ScalarValue::Boolean(
                    seq.next_element::<bool>()?
                        .ok_or_else(|| serde::de::Error::invalid_length(1, &self))?,
                )),
            )),
            _ => Err(serde::de::Error::custom(format!(
                "unknown availability reason argument value tag `{tag}`"
            ))),
        }
    }
}
