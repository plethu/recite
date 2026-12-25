//! What a name in generated code stands for.
use std::fmt;

#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(crate) enum Item {
    Type(String),
    /// One of a type's values.
    Value {
        value: String,
        type_name: String,
    },
    Speaker(String),
    Effect(String),
    Condition(String),
    /// Anything else, as a message describes it.
    Other(String),
}

impl From<&str> for Item {
    fn from(description: &str) -> Self {
        Self::Other(description.to_owned())
    }
}

impl fmt::Display for Item {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Type(name) => write!(formatter, "type `{name}`"),
            Self::Value { value, type_name } => {
                write!(formatter, "`{value}` in type `{type_name}`")
            }
            Self::Speaker(name) => write!(formatter, "speaker `{name}`"),
            Self::Effect(name) => write!(formatter, "effect `{name}`"),
            Self::Condition(name) => write!(formatter, "condition `{name}`"),
            Self::Other(description) => formatter.write_str(description),
        }
    }
}
