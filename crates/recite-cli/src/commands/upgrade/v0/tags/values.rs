use super::{IntoWrapped, collect_wrapped, from_value, unknown_tag};
use recite_core::compiled::{
    CompiledArgument, V0_ARGUMENT_TAG_IDENTIFIER, V0_ARGUMENT_TAG_VALUE, V0_SCALAR_TAG_BOOLEAN,
    V0_SCALAR_TAG_FLOAT, V0_SCALAR_TAG_INTEGER, V0_SCALAR_TAG_STRING, V0_VALUE_TAG_ARRAY,
    V0_VALUE_TAG_SCALAR,
};
use recite_core::{ScalarValue, Value};
use serde::Deserialize;

pub(in super::super) struct MsgArgument(pub(in super::super) CompiledArgument);
pub(in super::super) struct MsgValue(pub(in super::super) Value);
struct MsgScalarValue(ScalarValue);

impl<'de> Deserialize<'de> for MsgArgument {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let (tag, payload): (u8, serde_value::Value) = Deserialize::deserialize(deserializer)?;
        match tag {
            V0_ARGUMENT_TAG_IDENTIFIER => {
                let value: String = from_value("argument identifier", payload)?;
                Ok(Self(CompiledArgument::Identifier(value)))
            }
            V0_ARGUMENT_TAG_VALUE => Ok(Self(CompiledArgument::Value(
                from_value::<MsgScalarValue, D::Error>("argument value", payload)?.0,
            ))),
            _ => Err(unknown_tag("argument", tag)),
        }
    }
}

impl<'de> Deserialize<'de> for MsgValue {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let (tag, payload): (u8, serde_value::Value) = Deserialize::deserialize(deserializer)?;
        match tag {
            V0_VALUE_TAG_SCALAR => Ok(Self(Value::Scalar(
                from_value::<MsgScalarValue, D::Error>("scalar value", payload)?.0,
            ))),
            V0_VALUE_TAG_ARRAY => Ok(Self(Value::Array(collect_wrapped(from_value::<
                Vec<MsgScalarValue>,
                D::Error,
            >(
                "array value",
                payload,
            )?)))),
            _ => Err(unknown_tag("value", tag)),
        }
    }
}

impl<'de> Deserialize<'de> for MsgScalarValue {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let (tag, payload): (u8, serde_value::Value) = Deserialize::deserialize(deserializer)?;
        match tag {
            V0_SCALAR_TAG_STRING => Ok(Self(ScalarValue::String(from_value(
                "string scalar",
                payload,
            )?))),
            V0_SCALAR_TAG_INTEGER => Ok(Self(ScalarValue::Integer(from_value(
                "integer scalar",
                payload,
            )?))),
            V0_SCALAR_TAG_FLOAT => {
                let value = from_value("float scalar", payload)?;
                Ok(Self(ScalarValue::Float(value)))
            }
            V0_SCALAR_TAG_BOOLEAN => Ok(Self(ScalarValue::Boolean(from_value(
                "boolean scalar",
                payload,
            )?))),
            _ => Err(unknown_tag("scalar value", tag)),
        }
    }
}

impl IntoWrapped<CompiledArgument> for MsgArgument {
    fn into_wrapped(self) -> CompiledArgument {
        self.0
    }
}

impl IntoWrapped<ScalarValue> for MsgScalarValue {
    fn into_wrapped(self) -> ScalarValue {
        self.0
    }
}
