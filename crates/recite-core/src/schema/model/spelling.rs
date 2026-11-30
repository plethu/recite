//! Canonical source spellings of schema type references, condition return
//! types, metadata targets and metadata context selectors.
//!
//! Manifests, schema source export, canonical fingerprints, diagnostics and
//! editor tooling all spell these values through the impls below.

use std::fmt;
use std::str::FromStr;

use super::{ConditionReturnType, MetadataContextSelector, MetadataTarget, SchemaTypeRef};
use crate::lexical::{SPEAKER_FIELD, UnknownSpelling, is_symbol};

/// Nested `array:` prefixes accepted before a type reference is rejected.
const MAX_TYPE_REF_ARRAY_DEPTH: usize = 8;

const ENUM_PREFIX: &str = "enum";
const REGISTRY_PREFIX: &str = "registry";
const ARRAY_PREFIX: &str = "array";

impl SchemaTypeRef {
    /// The keyword that begins this type's spelling: the whole spelling for a
    /// scalar type, or the prefix before `:` for `enum`, `registry` and `array`.
    #[must_use]
    pub const fn keyword(&self) -> &'static str {
        match self {
            Self::String => "string",
            Self::Symbol => "symbol",
            Self::Int => "int",
            Self::Float => "float",
            Self::Bool => "bool",
            Self::Speaker => "speaker",
            Self::Enum(_) => ENUM_PREFIX,
            Self::Registry(_) => REGISTRY_PREFIX,
            Self::Array(_) => ARRAY_PREFIX,
        }
    }

    fn parse_at_depth(value: &str, depth: usize) -> Option<Self> {
        let scalar = [
            Self::String,
            Self::Symbol,
            Self::Int,
            Self::Float,
            Self::Bool,
            Self::Speaker,
        ]
        .into_iter()
        .find(|scalar| scalar.keyword() == value);
        if scalar.is_some() {
            return scalar;
        }
        let (keyword, rest) = value.split_once(':')?;
        match keyword {
            ENUM_PREFIX => symbol(rest).map(Self::Enum),
            REGISTRY_PREFIX => symbol(rest).map(Self::Registry),
            ARRAY_PREFIX if depth < MAX_TYPE_REF_ARRAY_DEPTH => {
                Self::parse_at_depth(rest, depth + 1).map(|inner| Self::Array(Box::new(inner)))
            }
            _ => None,
        }
    }
}

impl fmt::Display for SchemaTypeRef {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.keyword())?;
        match self {
            Self::Enum(name) | Self::Registry(name) => write!(formatter, ":{name}"),
            Self::Array(inner) => write!(formatter, ":{inner}"),
            Self::String | Self::Symbol | Self::Int | Self::Float | Self::Bool | Self::Speaker => {
                Ok(())
            }
        }
    }
}

impl FromStr for SchemaTypeRef {
    type Err = UnknownSpelling;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        Self::parse_at_depth(value, 0).ok_or_else(|| UnknownSpelling::new("type reference", value))
    }
}

impl ConditionReturnType {
    /// The keyword that begins this return type's spelling, shared with the
    /// matching [`SchemaTypeRef`] keyword.
    #[must_use]
    pub const fn keyword(&self) -> &'static str {
        match self {
            Self::Bool => SchemaTypeRef::Bool.keyword(),
            Self::Enum(_) => ENUM_PREFIX,
        }
    }
}

impl fmt::Display for ConditionReturnType {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.keyword())?;
        match self {
            Self::Bool => Ok(()),
            Self::Enum(name) => write!(formatter, ":{name}"),
        }
    }
}

impl FromStr for ConditionReturnType {
    type Err = UnknownSpelling;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value.parse() {
            Ok(SchemaTypeRef::Bool) => Ok(Self::Bool),
            Ok(SchemaTypeRef::Enum(name)) => Ok(Self::Enum(name)),
            _ => Err(UnknownSpelling::new("condition return type", value)),
        }
    }
}

impl MetadataTarget {
    /// Every target, in declaration order.
    pub const ALL: [Self; 4] = [Self::Block, Self::Choice, Self::Line, Self::Project];

    /// The canonical manifest spelling of this target.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Block => "block",
            Self::Choice => "choice",
            Self::Line => "line",
            Self::Project => "project",
        }
    }
}

impl fmt::Display for MetadataTarget {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

impl FromStr for MetadataTarget {
    type Err = UnknownSpelling;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        Self::ALL
            .into_iter()
            .find(|target| target.as_str() == value)
            .ok_or_else(|| UnknownSpelling::new("metadata target", value))
    }
}

impl MetadataContextSelector {
    /// The whole spelling of the speaker-field selector.
    const FIELD_SPEAKER: &str = "field:speaker";
    /// The keyword before `:` in a `metadata:<key>` selector.
    pub(super) const METADATA_KEYWORD: &str = "metadata";

    /// The header field this selector reads its context value from.
    #[must_use]
    pub fn header_field(&self) -> &str {
        match self {
            Self::FieldSpeaker => SPEAKER_FIELD,
            Self::MetadataKey(key) => key,
        }
    }
}

impl fmt::Display for MetadataContextSelector {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::FieldSpeaker => formatter.write_str(Self::FIELD_SPEAKER),
            Self::MetadataKey(key) => write!(formatter, "{}:{key}", Self::METADATA_KEYWORD),
        }
    }
}

impl FromStr for MetadataContextSelector {
    type Err = UnknownSpelling;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        if value == Self::FIELD_SPEAKER {
            return Ok(Self::FieldSpeaker);
        }
        value
            .strip_prefix(Self::METADATA_KEYWORD)
            .and_then(|rest| rest.strip_prefix(':'))
            .and_then(symbol)
            .map(Self::MetadataKey)
            .ok_or_else(|| UnknownSpelling::new("metadata context selector", value))
    }
}

fn symbol(value: &str) -> Option<String> {
    is_symbol(value).then(|| value.to_owned())
}
