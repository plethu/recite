//! The rule for names people choose, in any script.

use std::ops::{Range, RangeInclusive};

use unicode_ident::{is_xid_continue, is_xid_start};
use unicode_normalization::char::canonical_combining_class;
use unicode_normalization::{UnicodeNormalization, is_nfc};

const ZERO_WIDTH_NON_JOINER: char = '\u{200c}';
const ZERO_WIDTH_JOINER: char = '\u{200d}';
const IDEOGRAPHIC_SPACE: char = '\u{3000}';
const FULL_WIDTH_FORMS: RangeInclusive<char> = '\u{ff01}'..='\u{ff5e}';
const FULL_WIDTH_OFFSET: u32 = 0xff01 - '!' as u32;
/// The combining class of the signs that join two consonants, such as the Hindi virama.
const VIRAMA_CLASS: u8 = 9;

/// Why a value can't be a name. Offsets are in bytes from the start of the value.
#[derive(Clone, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub enum NameProblem {
    Empty,
    Character {
        offset: usize,
        character: char,
    },
    /// A character typed with an East Asian input method that has an ASCII form.
    FullWidth {
        offset: usize,
        character: char,
        ascii: char,
    },
    /// The same text has another spelling in code points, which would be a different name.
    NotNormalized {
        normalized: String,
    },
}

impl NameProblem {
    /// The bytes of `name` to point at.
    #[must_use]
    pub fn range(&self, name: &str) -> Range<usize> {
        match self {
            Self::Character { offset, character }
            | Self::FullWidth {
                offset, character, ..
            } => *offset..offset + character.len_utf8(),
            Self::Empty | Self::NotNormalized { .. } => 0..name.len(),
        }
    }
}

/// Returns whether `character` may begin a name.
#[must_use]
pub fn is_name_start(character: char) -> bool {
    character == '_' || is_xid_start(character)
}

/// Returns whether `character` may appear in a name after its first character.
#[must_use]
pub fn is_name_continue(character: char) -> bool {
    matches!(character, '_' | '.' | '-') || is_xid_continue(character)
}

/// Checks a name: a letter of any script or `_`, followed by letters, marks, digits, `_`, `.` or
/// `-`, in Unicode's NFC form.
///
/// Zero-width joiners change how some scripts are written, and are allowed only there: elsewhere
/// they'd make two names that look the same.
pub fn check_name(value: &str) -> Result<(), NameProblem> {
    let mut previous = None;
    for (offset, character) in value.char_indices() {
        if let Some(ascii) = full_width_ascii(character) {
            return Err(NameProblem::FullWidth {
                offset,
                character,
                ascii,
            });
        }
        let allowed = match (previous, character) {
            (None, _) => is_name_start(character),
            (Some(previous), ZERO_WIDTH_NON_JOINER | ZERO_WIDTH_JOINER) => {
                let next = value[offset + character.len_utf8()..].chars().next();
                joiner_changes_writing(previous, next)
            }
            (Some(_), _) => is_name_continue(character),
        };
        if !allowed {
            return Err(NameProblem::Character { offset, character });
        }
        previous = Some(character);
    }
    if previous.is_none() {
        return Err(NameProblem::Empty);
    }
    if !is_nfc(value) {
        return Err(NameProblem::NotNormalized {
            normalized: value.nfc().collect(),
        });
    }
    Ok(())
}

/// Returns whether [`check_name`] accepts `value`.
#[must_use]
pub fn is_name(value: &str) -> bool {
    check_name(value).is_ok()
}

fn full_width_ascii(character: char) -> Option<char> {
    match character {
        IDEOGRAPHIC_SPACE => Some(' '),
        _ if FULL_WIDTH_FORMS.contains(&character) => {
            char::from_u32(u32::from(character) - FULL_WIDTH_OFFSET)
        }
        _ => None,
    }
}

fn joiner_changes_writing(previous: char, next: Option<char>) -> bool {
    canonical_combining_class(previous) == VIRAMA_CLASS
        || is_cursive(previous) && next.is_some_and(is_cursive)
}

/// Whether `character` belongs to a script whose letters join, such as Arabic or Mongolian.
fn is_cursive(character: char) -> bool {
    is_xid_continue(character)
        && matches!(
            character,
            '\u{600}'..='\u{8ff}' | '\u{1800}'..='\u{18af}' | '\u{a840}'..='\u{a87f}'
        )
}

#[cfg(test)]
mod tests;
