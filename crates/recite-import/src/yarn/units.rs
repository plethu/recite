//! A line's text once Yarn's own escapes and expressions are read.
use super::expression::{remedy, tokens};
use super::scan::expression_len;
use crate::guidance::Advice;
use crate::script::expression::{Literal, literal};

/// Yarn puts values into a line before it looks for tags, so this is what tags are read from.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) enum Unit {
    Character(char),
    Variable(String),
}

pub(super) const BACKSLASH: Unit = Unit::Character('\\');

enum Piece<'a> {
    Character(char),
    /// An `{expression}`, with its braces.
    Expression(&'a str),
}

/// `source` once Yarn's own escapes are read.
fn pieces(source: &str) -> impl Iterator<Item = Piece<'_>> {
    let mut rest = source;
    std::iter::from_fn(move || {
        let character = rest.chars().next()?;
        let mut len = character.len_utf8();
        let piece = match character {
            '\\' => {
                let escaped = rest[1..].chars().next();
                let escaped =
                    escaped.filter(|next| matches!(next, '\\' | '<' | '>' | '{' | '}' | '#' | '/'));
                len += escaped.map_or(0, char::len_utf8);
                Piece::Character(escaped.unwrap_or('\\'))
            }
            '{' => {
                len = expression_len(rest);
                Piece::Expression(&rest[..len])
            }
            _ => Piece::Character(character),
        };
        rest = &rest[len..];
        Some(piece)
    })
}

/// `source` once Yarn's own escapes and expressions are read.
pub(super) fn units(source: &str) -> Result<Vec<Unit>, Advice> {
    let mut units = Vec::with_capacity(source.len());
    for piece in pieces(source) {
        match piece {
            Piece::Character(character) => units.push(Unit::Character(character)),
            Piece::Expression(expression) => units.append(&mut value(expression)?),
        }
    }
    Ok(units)
}

/// What an `{expression}` shows.
fn value(expression: &str) -> Result<Vec<Unit>, Advice> {
    let expression = braced(expression)?;
    let variable = expression.strip_prefix('$').filter(|name| {
        name.chars()
            .all(|character| character == '_' || character.is_alphanumeric())
    });
    let characters = |text: &str| text.chars().map(Unit::Character).collect();
    let tokens = tokens(expression).unwrap_or_default();
    match (variable, literal(&tokens)) {
        (Some(name), _) => Ok(vec![Unit::Variable(name.to_owned())]),
        (None, Some(Literal::Text(text))) => Ok(characters(&text)),
        (None, Some(Literal::Number(number))) => Ok(characters(&shown_number(&number))),
        _ => Err(Advice::with(
            format!("Recite can only show a variable here. Work out `{expression}` in your game."),
            remedy(&tokens),
        )),
    }
}

/// `source` as Yarn puts it in a string table, with a number for each expression.
pub(super) fn in_table(source: &str) -> String {
    let mut text = String::with_capacity(source.len());
    let mut count: usize = 0;
    for piece in pieces(source) {
        match piece {
            Piece::Character(character) => text.push(character),
            Piece::Expression(_) => {
                text.extend(["{", &count.to_string(), "}"]);
                count += 1;
            }
        }
    }
    text
}

/// The text of a string table's row, for the line that `source` is.
pub(super) fn from_table(row: &str, source: &str) -> Result<Vec<Unit>, String> {
    let values = pieces(source)
        .filter_map(|piece| match piece {
            Piece::Expression(expression) => {
                Some(value(expression).map_err(|advice| advice.detail.into_owned()))
            }
            Piece::Character(_) => None,
        })
        .collect::<Result<Vec<_>, _>>()?;
    let mut units = Vec::with_capacity(row.len());
    let mut rest = row;
    while let Some(character) = rest.chars().next() {
        if let Some((number, after)) = rest
            .strip_prefix('{')
            .and_then(|inner| inner.split_once('}'))
            && let Some(value) = number
                .parse()
                .ok()
                .and_then(|index: usize| values.get(index))
        {
            units.extend(value.iter().cloned());
            rest = after;
            continue;
        }
        units.push(Unit::Character(character));
        rest = &rest[character.len_utf8()..];
    }
    Ok(units)
}

/// What's inside an `{expression}`.
pub(super) fn braced(expression: &str) -> Result<&str, String> {
    expression
        .strip_prefix('{')
        .and_then(|rest| rest.strip_suffix('}'))
        .map(str::trim)
        .ok_or_else(|| "This `{` has no `}`.".to_owned())
}

/// Yarn's numbers have single precision, and lose any zeros that say nothing.
fn shown_number(number: &str) -> String {
    number
        .parse::<f32>()
        .map_or_else(|_| number.to_owned(), |number| number.to_string())
}

/// The name before the first colon, which Yarn reads as who's speaking.
pub(super) fn speaker(units: &[Unit]) -> Result<(Option<String>, &[Unit]), String> {
    let mut name = String::new();
    let mut rest = units;
    let mut problem = None;
    while let Some((unit, after)) = rest.split_first() {
        match unit {
            Unit::Character('\\') => {
                if let Some((Unit::Character(escaped), after)) = after.split_first()
                    && is_markup_escape(*escaped)
                {
                    name.push(*escaped);
                    rest = after;
                    continue;
                }
                name.push('\\');
            }
            Unit::Character(':') => {
                return match problem {
                    Some(problem) => Err(problem),
                    None if name.trim().is_empty() => Ok((None, units)),
                    None => Ok((Some(name.trim().to_owned()), after)),
                };
            }
            Unit::Character('[') => {
                problem =
                    Some("Recite can't have tags in a speaker's name. Take them out.".to_owned());
            }
            Unit::Character(character) => name.push(*character),
            Unit::Variable(variable) => {
                problem = Some(format!(
                    "Recite can't use a variable such as `${variable}` as a speaker. Write a \
                     line for each speaker, with a condition."
                ));
            }
        }
        rest = after;
    }
    Ok((None, units))
}

pub(super) const fn is_markup_escape(character: char) -> bool {
    matches!(character, '[' | ']' | '\\' | ':')
}

#[cfg(test)]
mod tests;
