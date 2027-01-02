use super::super::TableRows;
use super::MsgSourceSpan;
use crate::{
    ScalarValue, Value,
    compiled::{self, CompiledArgument, CompiledConditionCall, CompiledConditionExpression},
};
use serde::{Serialize, ser::SerializeTuple};

pub(in crate::compiled) enum Condition<E, C, Children> {
    Call(C),
    And(Children),
    Or(Children),
    Not(E),
}

impl<E: Serialize, C: Serialize, Children: Serialize> Serialize for Condition<E, C, Children> {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            Self::Call(call) => {
                serialize_tagged!(serializer, compiled::V0_CONDITION_TAG_CALL, call)
            }
            Self::And(children) => {
                serialize_tagged!(serializer, compiled::V0_CONDITION_TAG_AND, children)
            }
            Self::Or(children) => {
                serialize_tagged!(serializer, compiled::V0_CONDITION_TAG_OR, children)
            }
            Self::Not(child) => {
                serialize_tagged!(serializer, compiled::V0_CONDITION_TAG_NOT, child)
            }
        }
    }
}

#[derive(Clone, Copy)]
pub(in crate::compiled) struct OwnedExpression<'a>(
    pub(in crate::compiled) &'a CompiledConditionExpression,
);

impl Serialize for OwnedExpression<'_> {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let view = match self.0 {
            CompiledConditionExpression::Call(call) => Condition::Call(OwnedCall(call)),
            CompiledConditionExpression::And(children) => {
                Condition::And(TableRows(children.iter().map(OwnedExpression)))
            }
            CompiledConditionExpression::Or(children) => {
                Condition::Or(TableRows(children.iter().map(OwnedExpression)))
            }
            CompiledConditionExpression::Not(child) => Condition::Not(OwnedExpression(child)),
        };
        view.serialize(serializer)
    }
}

pub(in crate::compiled) struct OwnedCall<'a>(pub(in crate::compiled) &'a CompiledConditionCall);

impl Serialize for OwnedCall<'_> {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        MsgConditionCall(
            &self.0.function,
            TableRows(self.0.args.iter().map(MsgArgument::from)),
        )
        .serialize(serializer)
    }
}

pub(in crate::compiled) struct MsgConditionCall<'a, A>(
    pub(in crate::compiled) &'a str,
    pub(in crate::compiled) A,
);

impl<A: Serialize> Serialize for MsgConditionCall<'_, A> {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut tuple = serializer.serialize_tuple(compiled::V0_CONDITION_CALL_FIELDS as usize)?;
        tuple.serialize_element(self.0)?;
        tuple.serialize_element(&self.1)?;
        tuple.end()
    }
}

pub(in crate::compiled) enum MsgArgument<'a> {
    Identifier(&'a str),
    Value(MsgScalarValue<'a>),
}

impl<'a> From<&'a CompiledArgument> for MsgArgument<'a> {
    fn from(value: &'a CompiledArgument) -> Self {
        match value {
            CompiledArgument::Identifier(value) => Self::Identifier(value),
            CompiledArgument::Value(value) => Self::Value(value.into()),
        }
    }
}

impl Serialize for MsgArgument<'_> {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            Self::Identifier(value) => {
                serialize_tagged!(serializer, compiled::V0_ARGUMENT_TAG_IDENTIFIER, value)
            }
            Self::Value(value) => {
                serialize_tagged!(serializer, compiled::V0_ARGUMENT_TAG_VALUE, value)
            }
        }
    }
}

pub(in crate::compiled) enum MsgValue<'a, A> {
    Scalar(MsgScalarValue<'a>),
    Array(A),
}

pub(in crate::compiled) fn owned_value(value: &Value) -> impl Serialize + '_ {
    match value {
        Value::Scalar(value) => MsgValue::Scalar(value.into()),
        Value::Array(values) => MsgValue::Array(TableRows(values.iter().map(MsgScalarValue::from))),
    }
}

impl<A: Serialize> Serialize for MsgValue<'_, A> {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            Self::Scalar(value) => {
                serialize_tagged!(serializer, compiled::V0_VALUE_TAG_SCALAR, value)
            }
            Self::Array(value) => {
                serialize_tagged!(serializer, compiled::V0_VALUE_TAG_ARRAY, value)
            }
        }
    }
}

pub(in crate::compiled) enum MsgScalarValue<'a> {
    String(&'a str),
    Integer(i64),
    Float(f64),
    Boolean(bool),
}

impl<'a> From<&'a ScalarValue> for MsgScalarValue<'a> {
    fn from(value: &'a ScalarValue) -> Self {
        match value {
            ScalarValue::String(value) => Self::String(value),
            ScalarValue::Integer(value) => Self::Integer(*value),
            ScalarValue::Float(value) => Self::Float(*value),
            ScalarValue::Boolean(value) => Self::Boolean(*value),
        }
    }
}

impl Serialize for MsgScalarValue<'_> {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            Self::String(value) => {
                serialize_tagged!(serializer, compiled::V0_SCALAR_TAG_STRING, value)
            }
            Self::Integer(value) => {
                serialize_tagged!(serializer, compiled::V0_SCALAR_TAG_INTEGER, value)
            }
            Self::Float(value) => {
                serialize_tagged!(serializer, compiled::V0_SCALAR_TAG_FLOAT, value)
            }
            Self::Boolean(value) => {
                serialize_tagged!(serializer, compiled::V0_SCALAR_TAG_BOOLEAN, value)
            }
        }
    }
}

impl Serialize for MsgSourceSpan<'_> {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut tuple = serializer.serialize_tuple(compiled::V0_SOURCE_SPAN_FIELDS as usize)?;
        tuple.serialize_element(self.0)?;
        tuple.serialize_element(&self.1.line())?;
        tuple.serialize_element(&self.1.column())?;
        tuple.serialize_element(&self.2.map(|end| end.line()))?;
        tuple.serialize_element(&self.2.map(|end| end.column()))?;
        tuple.end()
    }
}
