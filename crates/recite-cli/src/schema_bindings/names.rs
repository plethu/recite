//! Turning schema names into names a host language accepts.

use std::collections::BTreeMap;
use std::fmt::Write;

use recite_core::lexical::{is_name_continue, is_name_start};
use recite_core::schema::{ConditionDefinition, EffectDefinition};
use unicode_normalization::UnicodeNormalization;

use super::BindingsError;
use super::item::Item;

/// `give_item`, `give-item` and `giveItem` as `GiveItem`.
pub(crate) fn pascal_case(name: &str) -> String {
    let mut cased = String::with_capacity(name.len());
    let mut starts_word = true;
    for letter in name.chars() {
        if !is_in_word(letter) {
            starts_word = true;
        } else if starts_word && !has_unused_capitals(letter) {
            cased.extend(letter.to_uppercase());
            starts_word = false;
        } else {
            cased.push(letter);
            starts_word = false;
        }
    }
    as_identifier(&cased)
}

/// The type every language gives an effect.
pub(crate) fn effect_type(name: &str, effect: &EffectDefinition) -> String {
    pascal_case(effect.code_name.as_deref().unwrap_or(name)) + "Effect"
}

/// The type every language gives a condition.
pub(crate) fn condition_type(name: &str, condition: &ConditionDefinition) -> String {
    pascal_case(condition.code_name.as_deref().unwrap_or(name)) + "Condition"
}

/// `give_item`, `give-item` and `GiveItem` as `giveItem`, and `HTTPGet` as `httpGet`.
pub(crate) fn camel_case(name: &str) -> String {
    let cased = pascal_case(name);
    let capitals = cased
        .chars()
        .take_while(|letter| letter.is_uppercase() && !has_unused_capitals(*letter))
        .count();
    let starts_next_word =
        capitals > 1 && cased.chars().nth(capitals).is_some_and(char::is_lowercase);
    let lowered = capitals - usize::from(starts_next_word);
    let first = cased.chars().take(lowered).flat_map(char::to_lowercase);
    first.chain(cased.chars().skip(lowered)).collect()
}

/// `giveItem`, `give-item` and `GiveItem` as `give_item`.
pub(crate) fn snake_case(name: &str) -> String {
    let mut cased = String::with_capacity(name.len());
    let mut after_lowercase = false;
    for letter in name.chars() {
        let separates = !is_in_word(letter);
        let is_capital = letter.is_uppercase() && !has_unused_capitals(letter);
        let starts_word = separates || (is_capital && after_lowercase);
        if starts_word && !cased.is_empty() && !cased.ends_with('_') {
            cased.push('_');
        }
        if is_capital {
            cased.extend(letter.to_lowercase());
        } else if !separates {
            cased.push(letter);
        }
        after_lowercase = !separates && !is_capital;
    }
    cased.truncate(cased.trim_end_matches('_').len());
    as_identifier(&cased)
}

/// `giveItem`, `give-item` and `GiveItem` as `GIVE_ITEM`.
pub(crate) fn constant_case(name: &str) -> String {
    let mut cased = String::with_capacity(name.len());
    for letter in snake_case(name).chars() {
        if has_unused_capitals(letter) {
            cased.push(letter);
        } else {
            cased.extend(letter.to_uppercase());
        }
    }
    cased
}

fn as_identifier(cased: &str) -> String {
    let start = if cased.starts_with(|first| !is_name_start(first)) {
        "_"
    } else {
        ""
    };
    start.chars().chain(cased.nfc()).collect()
}

/// Whether every language takes `letter` as part of a word. `_`, `.` and `-` separate words, and C#
/// refuses the other characters listed here although Unicode allows them in identifiers.
fn is_in_word(letter: char) -> bool {
    is_name_continue(letter)
        && !matches!(
            letter,
            '_' | '.' | '-' | '·' | '\u{387}' | '・' | '\u{ff65}' | '℘' | '℮' | '\u{1369}'
                ..='\u{1371}' | '\u{19da}'
        )
}

/// Georgian and Cherokee have a second set of letters in Unicode that ordinary writing doesn't use
/// to begin a word.
fn has_unused_capitals(letter: char) -> bool {
    matches!(
        letter,
        '\u{10d0}'..='\u{10ff}' | '\u{13a0}'..='\u{13fd}' | '\u{ab70}'..='\u{abbf}'
    )
}

/// Unity and Godot save an enum field as its number, so a value's number can't depend on the other
/// values.
/// This is 32-bit FNV-1a.
pub(crate) fn stable_number(value: &str) -> i32 {
    const OFFSET_BASIS: u32 = 0x811c_9dc5;
    const PRIME: u32 = 0x0100_0193;
    value
        .bytes()
        .fold(OFFSET_BASIS, |hash, byte| {
            (hash ^ u32::from(byte)).wrapping_mul(PRIME)
        })
        .cast_signed()
}

/// A string literal, as C#, GDScript and TypeScript all write it.
pub(crate) fn quoted(text: &str) -> String {
    let mut quoted = String::from("\"");
    for letter in text.chars() {
        match letter {
            '"' | '\\' => quoted.extend(['\\', letter]),
            letter if letter.is_control() || matches!(letter, '\u{2028}' | '\u{2029}') => {
                let _ = write!(quoted, "\\u{:04x}", u32::from(letter));
            }
            letter => quoted.push(letter),
        }
    }
    quoted + "\""
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Language {
    CSharp,
    GdScript,
    TypeScript,
}

impl Language {
    /// The C# compiler reads a file as UTF-16 and refuses letters that take two units.
    fn refuses(self, letter: char) -> bool {
        self == Self::CSharp && letter.len_utf16() > 1
    }

    pub(crate) fn is_identifier(self, name: &str) -> bool {
        name.starts_with(is_name_start)
            && name
                .chars()
                .all(|letter| (letter == '_' || is_in_word(letter)) && !self.refuses(letter))
    }
}

/// The names taken in one scope of the generated file, with what each stands for.
pub(crate) struct Scope {
    language: Language,
    taken: BTreeMap<String, Item>,
}

impl Scope {
    pub(crate) fn new(language: Language) -> Self {
        Self {
            language,
            taken: BTreeMap::new(),
        }
    }

    pub(crate) fn reserving<'name>(
        language: Language,
        names: impl IntoIterator<Item = &'name str>,
        owner: &str,
    ) -> Self {
        let taken = names
            .into_iter()
            .map(|name| (name.to_owned(), owner.into()))
            .collect();
        Self { language, taken }
    }

    /// Takes `name` for `source`.
    pub(crate) fn claim(&mut self, name: String, source: Item) -> Result<String, BindingsError> {
        if name.is_empty() {
            return Err(BindingsError::NoName { item: source });
        }
        if let Some(letter) = name.chars().find(|letter| self.language.refuses(*letter)) {
            return Err(BindingsError::Letter {
                item: source,
                letter,
            });
        }
        // C# compares names without their joiners.
        let compared = name.replace(['\u{200c}', '\u{200d}'], "");
        if let Some(taken) = self.taken.get(&compared) {
            return Err(BindingsError::Clash {
                name,
                first: taken.clone(),
                second: source,
            });
        }
        self.taken.insert(compared, source);
        Ok(name)
    }

    /// Takes `name` for `source`, with a number if it's taken, or `fallback` if the language can't
    /// have it.
    pub(crate) fn claim_like(
        &mut self,
        name: &str,
        fallback: &str,
        source: &Item,
    ) -> Result<String, BindingsError> {
        let mut name = name;
        let mut number = 1;
        loop {
            let candidate = match number {
                1 => name.to_owned(),
                _ => format!("{name}_{number}"),
            };
            match self.claim(candidate, source.clone()) {
                Err(BindingsError::Clash { .. }) => number += 1,
                Err(BindingsError::NoName { .. } | BindingsError::Letter { .. })
                    if name != fallback =>
                {
                    name = fallback;
                }
                claimed => return claimed,
            }
        }
    }
}
