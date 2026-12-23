//! Turning schema names into names a host language accepts.

use std::collections::BTreeMap;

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

/// The names taken in one scope of the generated file, with what each stands for.
#[derive(Default)]
pub(super) struct Scope(BTreeMap<String, String>);

impl Scope {
    pub(super) fn reserving(names: &[&str], owner: &str) -> Self {
        let taken = names
            .iter()
            .map(|name| ((*name).to_owned(), owner.to_owned()));
        Self(taken.collect())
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
