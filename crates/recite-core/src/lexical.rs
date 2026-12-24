//! Lexical rules shared by the source parser, schema manifests and compiled
//! asset validation.
//!
//! Each rule has one definition here so tooling cannot accept a name that the
//! parser or the schema loader would reject.

use std::fmt;

mod name;
mod refused_later;

pub use name::{
    NameProblem, PlaceholderSuggestion, check_name, is_name, is_name_continue, is_name_start,
    is_placeholder_continue, is_placeholder_name, is_placeholder_start, suggest_placeholder_name,
};
pub(crate) use name::{has_name_shape, has_placeholder_shape, visible_character};
pub use refused_later::name_refused_later;

/// The header field that names a block's default speaker or a line's speaker.
pub const SPEAKER_FIELD: &str = "speaker";

/// The header field that declares one placeholder's type and the game value it reads.
pub const BIND_FIELD: &str = "bind";

/// The header field that names the input whose value picks a plural line's form.
pub const PLURAL_FIELD: &str = "plural";

/// Returns whether `character` may begin an ASCII symbol. [`is_name_start`] covers every script.
#[must_use]
pub const fn is_symbol_start(character: char) -> bool {
    character.is_ascii_alphabetic() || character == '_'
}

/// Returns whether `character` may continue an ASCII symbol after its first character.
/// [`is_name_continue`] covers every script.
#[must_use]
pub const fn is_symbol_continue(character: char) -> bool {
    character.is_ascii_alphanumeric() || matches!(character, '_' | '.' | '-')
}

/// Returns whether `value` is an ASCII symbol: a letter or `_`, followed by letters, digits, `_`,
/// `.` or `-`. Names people choose follow [`check_name`] instead.
#[must_use]
pub fn is_symbol(value: &str) -> bool {
    let mut chars = value.chars();
    chars.next().is_some_and(is_symbol_start) && chars.all(is_symbol_continue)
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
