//! Dialogue arguments as Rust values.

use recite_runtime::DialogueArgument;

use super::ReciteEnumValues;
use crate::schema::ReciteType;

/// A Rust type an argument can be read into. For a registry's IDs, derive it on a newtype with
/// `#[derive(ReciteId)]`.
pub trait ReciteArgument: ReciteType + Sized {
    /// The schema enum it reads, if it is one.
    const ENUM: Option<ReciteEnumValues> = None;

    /// `None` when the argument is another type, or a value this one doesn't have.
    fn from_argument(argument: &DialogueArgument) -> Option<Self>;
}

impl ReciteArgument for String {
    fn from_argument(argument: &DialogueArgument) -> Option<Self> {
        match argument {
            DialogueArgument::String(value) | DialogueArgument::Identifier(value) => {
                Some(value.clone())
            }
            _ => None,
        }
    }
}

impl ReciteArgument for bool {
    fn from_argument(argument: &DialogueArgument) -> Option<Self> {
        match argument {
            DialogueArgument::Boolean(value) => Some(*value),
            _ => None,
        }
    }
}

impl ReciteArgument for i64 {
    fn from_argument(argument: &DialogueArgument) -> Option<Self> {
        match argument {
            DialogueArgument::Integer(value) => Some(*value),
            _ => None,
        }
    }
}

impl ReciteArgument for i32 {
    fn from_argument(argument: &DialogueArgument) -> Option<Self> {
        i64::from_argument(argument)?.try_into().ok()
    }
}

impl ReciteArgument for f64 {
    fn from_argument(argument: &DialogueArgument) -> Option<Self> {
        match argument {
            DialogueArgument::Float(value) => Some(*value),
            _ => None,
        }
    }
}

/// Why a call's arguments don't fit its Rust type. The dialogue was compiled against another
/// version of the schema.
#[derive(Clone, Debug, PartialEq, thiserror::Error)]
#[non_exhaustive]
pub enum ReciteArgumentError {
    #[error("expected {expected} arguments, found {found}")]
    Count { expected: usize, found: usize },
    #[error("argument `{parameter}` can't be {found:?}")]
    Value {
        parameter: &'static str,
        found: DialogueArgument,
    },
}

impl ReciteArgumentError {
    #[doc(hidden)]
    pub fn check_count(arguments: &[DialogueArgument], expected: usize) -> Result<(), Self> {
        if arguments.len() == expected {
            return Ok(());
        }
        Err(Self::Count {
            expected,
            found: arguments.len(),
        })
    }

    #[doc(hidden)]
    pub fn check_type<T: ReciteArgument>(
        parameter: &'static str,
        argument: &DialogueArgument,
    ) -> Result<T, Self> {
        T::from_argument(argument).ok_or_else(|| Self::Value {
            parameter,
            found: argument.clone(),
        })
    }
}
