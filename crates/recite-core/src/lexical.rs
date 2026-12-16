//! Lexical rules shared by the source parser, schema manifests and compiled
//! asset validation.
//!
//! Each rule has one definition here so tooling cannot accept a name that the
//! parser or the schema loader would reject.

use std::fmt;

/// The header field that names a block's default speaker or a line's speaker.
pub const SPEAKER_FIELD: &str = "speaker";

/// The header field that declares one placeholder's type and the game value it reads.
pub const BIND_FIELD: &str = "bind";

/// The header field that names the input whose value picks a plural line's form.
pub const PLURAL_FIELD: &str = "plural";

/// Returns whether `character` may begin a symbol.
#[must_use]
pub const fn is_symbol_start(character: char) -> bool {
    character.is_ascii_alphabetic() || character == '_'
}

/// Returns whether `character` may continue a symbol after its first character.
#[must_use]
pub const fn is_symbol_continue(character: char) -> bool {
    character.is_ascii_alphanumeric() || matches!(character, '_' | '.' | '-')
}

/// Returns whether `value` is a symbol: an ASCII letter or `_`, followed by
/// ASCII letters, digits, `_`, `.` or `-`.
///
/// Symbols name schema definitions (enums, registries, functions, metadata
/// keys) and appear as bare identifier values in source headers and
/// condition or effect arguments.
#[must_use]
pub fn is_symbol(value: &str) -> bool {
    let mut chars = value.chars();
    chars.next().is_some_and(is_symbol_start) && chars.all(is_symbol_continue)
}

/// Returns whether `value` is a text placeholder name: an ASCII lowercase
/// letter followed by ASCII lowercase letters, digits or `_`.
#[must_use]
pub fn is_placeholder_name(value: &str) -> bool {
    let mut chars = value.chars();
    chars.next().is_some_and(|first| first.is_ascii_lowercase())
        && chars.all(|character| {
            character.is_ascii_lowercase() || character.is_ascii_digit() || character == '_'
        })
}

/// A source spelling that does not name any variant of a language enum.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct UnknownSpelling {
    kind: &'static str,
    found: String,
}

impl UnknownSpelling {
    pub(crate) fn new(kind: &'static str, found: &str) -> Self {
        Self {
            kind,
            found: found.to_owned(),
        }
    }

    /// The language concept that was being parsed, such as `effect mode`.
    #[must_use]
    pub fn kind(&self) -> &'static str {
        self.kind
    }

    /// The rejected spelling.
    #[must_use]
    pub fn found(&self) -> &str {
        &self.found
    }
}

impl fmt::Display for UnknownSpelling {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "unknown {} `{}`", self.kind, self.found)
    }
}

impl std::error::Error for UnknownSpelling {}
