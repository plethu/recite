//! Yarn's markup tags.
use recite_core::markup::is_tag_name_char;

use super::units::{BACKSLASH, Unit};

#[derive(Clone, Copy, Eq, PartialEq)]
pub(super) enum TagKind {
    Open,
    Close,
    /// Opens and closes at once.
    Empty,
}

pub(super) struct Tag {
    /// Empty for `[/]`, which closes every tag.
    pub(super) name: String,
    pub(super) kind: TagKind,
    /// A value given straight to the tag has the tag's own name.
    pub(super) properties: Vec<(String, Vec<Unit>)>,
}

impl Tag {
    /// Reads a tag from after its `[`, and returns what follows its `]`.
    pub(super) fn read(units: &[Unit]) -> Result<(Self, &[Unit]), String> {
        let unfinished = || "This tag has no `]`.".to_owned();
        let mut rest = trim(units);
        let closes = take(&mut rest, '/');
        rest = trim(rest);
        let mut tag = Self {
            name: word(&mut rest),
            kind: if closes {
                TagKind::Close
            } else {
                TagKind::Open
            },
            properties: Vec::new(),
        };
        if tag.name.is_empty() && !closes {
            return Err("This tag has no name. Write `\\[` for a bracket in text.".to_owned());
        }
        if take(&mut rest, '=') {
            tag.properties
                .push((tag.name.clone(), value(&mut rest).ok_or_else(unfinished)?));
        }
        loop {
            rest = trim(rest);
            if take(&mut rest, ']') {
                return Ok((tag, rest));
            }
            if take(&mut rest, '/') {
                tag.kind = TagKind::Empty;
                continue;
            }
            let name = word(&mut rest);
            rest = trim(rest);
            if name.is_empty() || !take(&mut rest, '=') {
                return Err(unfinished());
            }
            tag.properties
                .push((name, value(&mut rest).ok_or_else(unfinished)?));
        }
    }
}

fn trim(units: &[Unit]) -> &[Unit] {
    let start = units
        .iter()
        .position(|unit| !matches!(unit, Unit::Character(character) if character.is_whitespace()))
        .unwrap_or(units.len());
    &units[start..]
}

fn take(units: &mut &[Unit], expected: char) -> bool {
    match units.split_first() {
        Some((Unit::Character(character), rest)) if *character == expected => {
            *units = rest;
            true
        }
        _ => false,
    }
}

fn word(units: &mut &[Unit]) -> String {
    let mut word = String::new();
    while let Some((Unit::Character(character), rest)) = units.split_first()
        && is_tag_name_char(*character)
    {
        word.push(*character);
        *units = rest;
    }
    word
}

fn value(units: &mut &[Unit]) -> Option<Vec<Unit>> {
    *units = trim(units);
    let mut value = Vec::new();
    if take(units, '"') {
        loop {
            let (unit, rest) = units.split_first()?;
            *units = rest;
            match unit {
                Unit::Character('"') => return Some(value),
                Unit::Character('\\') if matches!(rest.first(), Some(Unit::Character('"'))) => {
                    value.push(Unit::Character('"'));
                    *units = &rest[1..];
                }
                // The pair is read as one character when the value is written.
                Unit::Character('\\') if rest.first() == Some(&BACKSLASH) => {
                    value.extend([BACKSLASH, BACKSLASH]);
                    *units = &rest[1..];
                }
                unit => value.push(unit.clone()),
            }
        }
    }
    while let Some((unit, rest)) = units.split_first() {
        let ends = matches!(unit, Unit::Character(character)
            if character.is_whitespace() || matches!(character, ']' | '/'));
        if ends {
            break;
        }
        value.push(unit.clone());
        *units = rest;
    }
    (!value.is_empty()).then_some(value)
}
