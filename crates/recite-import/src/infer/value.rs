//! The type a value has everywhere it's used.
use recite_core::schema::SchemaTypeRef;

use crate::dialogue::values::Scalar;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Kind {
    Integer,
    Float,
    Boolean,
    /// A bare word.
    Symbol,
    Text,
}

impl Kind {
    pub(super) const fn of(value: &Scalar<'_>) -> Self {
        match value {
            Scalar::Identifier { .. } => Self::Symbol,
            Scalar::String(_) => Self::Text,
            Scalar::Integer(_) => Self::Integer,
            Scalar::Float(_) => Self::Float,
            Scalar::Boolean(_) => Self::Boolean,
        }
    }

    /// The type that both can be written as.
    pub(super) fn join(self, other: Self) -> Self {
        match (self, other) {
            _ if self == other => self,
            (Self::Integer, Self::Float) | (Self::Float, Self::Integer) => Self::Float,
            _ => Self::Text,
        }
    }

    pub(super) fn apply(self, value: &mut Scalar<'_>) {
        let text = match (self, &*value) {
            (Self::Float, Scalar::Integer(integer)) => {
                if let Ok(float) = integer.to_string().parse() {
                    *value = Scalar::Float(float);
                }
                return;
            }
            (Self::Text, Scalar::Identifier { identifier }) => identifier.to_string(),
            (Self::Text, Scalar::Integer(integer)) => integer.to_string(),
            (Self::Text, Scalar::Float(float)) => float.to_string(),
            (Self::Text, Scalar::Boolean(boolean)) => boolean.to_string(),
            _ => return,
        };
        *value = Scalar::String(text.into());
    }

    pub(super) const fn type_ref(self) -> SchemaTypeRef {
        match self {
            Self::Integer => SchemaTypeRef::Int,
            Self::Float => SchemaTypeRef::Float,
            Self::Boolean => SchemaTypeRef::Bool,
            Self::Symbol => SchemaTypeRef::Symbol,
            Self::Text => SchemaTypeRef::String,
        }
    }
}
