//! Metadata, calls and conditions.
use std::borrow::Cow;

use serde::{Deserialize, Serialize};
use serde_json::Value;

pub(crate) type Metadata<'a> = Vec<MetadataEntry<'a>>;

/// A list, because a key can repeat.
#[derive(Deserialize, Serialize)]
pub(crate) struct MetadataEntry<'a> {
    pub(crate) key: Cow<'a, str>,
    pub(crate) value: MetadataValue<'a>,
}

#[derive(Deserialize, Serialize)]
#[serde(try_from = "Value", untagged)]
pub(crate) enum MetadataValue<'a> {
    Scalar(Scalar<'a>),
    List(Vec<Scalar<'a>>),
}

#[derive(Deserialize, Serialize)]
#[serde(try_from = "Value", untagged)]
pub(crate) enum Scalar<'a> {
    /// A bare word, such as a registry's value, rather than a string.
    Identifier {
        identifier: Cow<'a, str>,
    },
    String(Cow<'a, str>),
    Integer(i64),
    Float(f64),
    Boolean(bool),
}

#[derive(Debug, thiserror::Error)]
#[error("expected text, a number, true, false or an identifier, not {0}")]
pub(crate) struct NotScalar(Value);

/// Serde can't read an untagged float itself while `serde_json` keeps numbers as they're spelled.
impl TryFrom<Value> for Scalar<'_> {
    type Error = NotScalar;

    fn try_from(value: Value) -> Result<Self, Self::Error> {
        match &value {
            Value::Bool(value) => Ok(Self::Boolean(*value)),
            Value::String(text) => Ok(Self::String(text.clone().into())),
            Value::Number(number) => match (number.as_i64(), number.as_f64()) {
                (Some(integer), _) => Ok(Self::Integer(integer)),
                (None, Some(float)) if number.to_string().contains(['.', 'e', 'E']) => {
                    Ok(Self::Float(float))
                }
                (None, _) => Err(NotScalar(value)),
            },
            Value::Object(properties) => match properties.get("identifier") {
                Some(Value::String(identifier)) => Ok(Self::Identifier {
                    identifier: identifier.clone().into(),
                }),
                _ => Err(NotScalar(value)),
            },
            Value::Null | Value::Array(_) => Err(NotScalar(value)),
        }
    }
}

impl TryFrom<Value> for MetadataValue<'_> {
    type Error = NotScalar;

    fn try_from(value: Value) -> Result<Self, Self::Error> {
        match value {
            Value::Array(values) => values
                .into_iter()
                .map(Scalar::try_from)
                .collect::<Result<_, _>>()
                .map(Self::List),
            value => Scalar::try_from(value).map(Self::Scalar),
        }
    }
}

#[derive(Deserialize, Serialize)]
pub(crate) struct Call<'a> {
    pub(crate) function: Cow<'a, str>,
    /// In schema order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) args: Vec<Arg<'a>>,
}

#[derive(Deserialize, Serialize)]
pub(crate) struct Arg<'a> {
    /// The parameter's, when there's a schema to name it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) parameter: Option<Cow<'a, str>>,
    pub(crate) value: Scalar<'a>,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Condition<'a> {
    Call(Call<'a>),
    All(Vec<Condition<'a>>),
    Any(Vec<Condition<'a>>),
    Not(Box<Condition<'a>>),
}
