//! Source files that give a game one type for each effect and condition in its schema.

mod csharp;
mod names;
#[cfg(test)]
mod tests;

use std::fmt;

pub(crate) use csharp::unity;

/// Why a schema has no bindings.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum BindingsError {
    Clash {
        name: String,
        first: String,
        second: String,
    },
    NoName {
        item: String,
    },
    Array {
        item: String,
    },
    Namespace(String),
}

impl fmt::Display for BindingsError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Clash {
                name,
                first,
                second,
            } => write!(
                formatter,
                "{first} and {second} would both be called `{name}`; rename one in the schema"
            ),
            Self::NoName { item } => {
                write!(formatter, "{item} has no letters or digits to name it by")
            }
            Self::Array { item } => {
                write!(formatter, "{item} is an array, which dialogue can't pass")
            }
            Self::Namespace(namespace) => {
                write!(formatter, "`{namespace}` isn't a C# namespace")
            }
        }
    }
}

impl std::error::Error for BindingsError {}
