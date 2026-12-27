//! A line's text once Yarn's own escapes and expressions are read.
use super::expression::literal;
use super::scan::expression_len;
use crate::script::expression::Literal;

/// Yarn puts values into a line before it looks for tags, so this is what tags are read from.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) enum Unit {
    Character(char),
    Variable(String),
}

pub(super) const BACKSLASH: Unit = Unit::Character('\\');

/// `source` once Yarn's own escapes and expressions are read.
pub(super) fn units(source: &str) -> Result<Vec<Unit>, String> {
    let mut units = Vec::with_capacity(source.len());
    let mut rest = source;
    while let Some(character) = rest.chars().next() {
        let mut len = character.len_utf8();
        match character {
            '\\' => match rest[1..].chars().next() {
                Some(escaped) if matches!(escaped, '\\' | '<' | '>' | '{' | '}' | '#' | '/') => {
                    units.push(Unit::Character(escaped));
                    len += 1;
                }
                _ => units.push(BACKSLASH),
            },
            '{' => {
                len = expression_len(rest);
                let expression = braced(&rest[..len])?;
                let variable = expression.strip_prefix('$').filter(|name| {
                    name.chars()
                        .all(|character| character == '_' || character.is_alphanumeric())
                });
                match (variable, literal(expression)) {
                    (Some(name), _) => units.push(Unit::Variable(name.to_owned())),
                    (None, Some(Literal::Text(text))) => {
                        units.extend(text.chars().map(Unit::Character));
                    }
                    (None, Some(Literal::Number(number))) => {
                        units.extend(shown_number(&number).chars().map(Unit::Character));
                    }
                    _ => {
                        return Err(format!(
                            "Recite can only show a variable here. Work out `{expression}` in \
                             your game."
                        ));
                    }
                }
            }
            _ => units.push(Unit::Character(character)),
        }
        rest = &rest[len..];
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
