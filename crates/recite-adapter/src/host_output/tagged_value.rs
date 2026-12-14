use recite_runtime::{ConditionArgument, DialogueArgument};
use serde::Serialize;

/// The shared named-map representation for condition, effect and reason values.
/// ABI-v0 tags and field order are independent of compiled-asset encoding, so
/// this stays separate from [`DialogueArgument`] as the hosts' wire format.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(rename = "TaggedValue"))]
#[serde(tag = "kind", rename_all = "snake_case")]
#[non_exhaustive]
pub enum TaggedValue {
    Identifier { value: String },
    String { value: String },
    Integer { value: i64 },
    Float { value: f64 },
    Boolean { value: bool },
}

impl From<ConditionArgument<'_>> for TaggedValue {
    fn from(argument: ConditionArgument<'_>) -> Self {
        match argument {
            ConditionArgument::Identifier(value) => Self::Identifier {
                value: value.to_owned(),
            },
            ConditionArgument::String(value) => Self::String {
                value: value.to_owned(),
            },
            ConditionArgument::Integer(value) => Self::Integer { value },
            ConditionArgument::Float(value) => Self::Float { value },
            ConditionArgument::Boolean(value) => Self::Boolean { value },
        }
    }
}

impl From<DialogueArgument> for TaggedValue {
    fn from(argument: DialogueArgument) -> Self {
        match argument {
            DialogueArgument::Identifier(value) => Self::Identifier { value },
            DialogueArgument::String(value) => Self::String { value },
            DialogueArgument::Integer(value) => Self::Integer { value },
            DialogueArgument::Float(value) => Self::Float { value },
            DialogueArgument::Boolean(value) => Self::Boolean { value },
        }
    }
}
