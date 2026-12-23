//! Turning schema names into names a host language accepts.

use std::collections::BTreeMap;
use std::fmt::Write;

use super::BindingsError;

/// `give_item`, `give-item` and `giveItem` as `GiveItem`.
pub(super) fn pascal_case(name: &str) -> String {
    let mut cased = String::with_capacity(name.len());
    let mut starts_word = true;
    for letter in name.chars() {
        if !letter.is_alphabetic() && !letter.is_ascii_digit() {
            starts_word = true;
        } else if starts_word {
            cased.extend(letter.to_uppercase());
            starts_word = false;
        } else {
            cased.push(letter);
        }
    }
    if cased.starts_with(|first: char| first.is_ascii_digit()) {
        cased.insert(0, '_');
    }
    cased
}

/// `giveItem`, `give-item` and `GiveItem` as `give_item`.
pub(super) fn snake_case(name: &str) -> String {
    let mut cased = String::with_capacity(name.len());
    let mut after_lowercase = false;
    for letter in name.chars() {
        let separates = !letter.is_alphabetic() && !letter.is_ascii_digit();
        let starts_word = separates || (letter.is_uppercase() && after_lowercase);
        if starts_word && !cased.is_empty() && !cased.ends_with('_') {
            cased.push('_');
        }
        if !separates {
            cased.extend(letter.to_lowercase());
        }
        after_lowercase = !separates && !letter.is_uppercase();
    }
    cased.truncate(cased.trim_end_matches('_').len());
    if cased.starts_with(|first: char| first.is_ascii_digit()) {
        cased.insert(0, '_');
    }
    cased
}

/// Unity and Godot save an enum field as its number, so a value's number can't depend on the other
/// values.
/// This is 32-bit FNV-1a.
pub(super) fn stable_number(value: &str) -> i32 {
    const OFFSET_BASIS: u32 = 0x811c_9dc5;
    const PRIME: u32 = 0x0100_0193;
    value
        .bytes()
        .fold(OFFSET_BASIS, |hash, byte| {
            (hash ^ u32::from(byte)).wrapping_mul(PRIME)
        })
        .cast_signed()
}

/// A string literal, as both C# and GDScript write it.
pub(super) fn quoted(text: &str) -> String {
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

/// The names taken in one scope of the generated file, with what each stands for.
#[derive(Default)]
pub(super) struct Scope(BTreeMap<String, String>);

impl Scope {
    pub(super) fn reserving<'name>(
        names: impl IntoIterator<Item = &'name str>,
        owner: &str,
    ) -> Self {
        let taken = names.into_iter();
        Self(
            taken
                .map(|name| (name.to_owned(), owner.to_owned()))
                .collect(),
        )
    }

    /// Takes `name` for `source`, such as "effect `give_item`".
    pub(super) fn claim(&mut self, name: String, source: String) -> Result<String, BindingsError> {
        if name.is_empty() {
            return Err(BindingsError::NoName { item: source });
        }
        if let Some(taken) = self.0.get(&name) {
            return Err(BindingsError::Clash {
                name,
                first: taken.clone(),
                second: source,
            });
        }
        self.0.insert(name.clone(), source);
        Ok(name)
    }
}
