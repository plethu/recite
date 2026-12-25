//! Dialogue text that shows as it's written, whichever story format reads it.
use std::ops::Range;

/// Shows as nothing, and keeps what's on either side of it apart.
const INVISIBLE_BREAK: char = '\u{200b}';

/// A piece of text, once Recite's own syntax is read.
pub(super) enum Unit {
    Character(char),
    /// Written as it is.
    Variable(String),
}

/// `units` as the text of a passage. HTML entities are the one escape every story format reads.
pub(super) fn passage(units: &[Unit]) -> String {
    let mut written = String::new();
    for (index, unit) in units.iter().enumerate() {
        match unit {
            Unit::Variable(name) => {
                if is_after_variable(units, index) {
                    written.push_str("&#8203;");
                }
                written.push_str(name);
            }
            // A line break of its own shows as a space in some story formats.
            Unit::Character('\r') if character(units, index + 1) == Some('\n') => {}
            Unit::Character('\n' | '\r') => written.push_str("<br>"),
            Unit::Character(character) if is_syntax(units, index, *character) => {
                written.extend(["&#", &u32::from(*character).to_string(), ";"]);
            }
            Unit::Character(character) => written.push(*character),
        }
    }
    written
}

/// `units` as the text of a link, and whether any of it had to change. Some story formats show an
/// entity there as it's written, so what they'd read as syntax becomes something like it.
pub(super) fn link(units: &[Unit]) -> (String, bool) {
    let mut written = String::new();
    let mut is_changed = false;
    let mut index = 0;
    while let Some(unit) = units.get(index) {
        if joins_variable(units, index) {
            written.push(INVISIBLE_BREAK);
        }
        let (own, len) = match unit {
            Unit::Variable(name) => {
                written.push_str(name);
                index += 1;
                continue;
            }
            Unit::Character(own) => (*own, arrow(units, index).map_or(1, |_| 2)),
        };
        let replaced = arrow(units, index).or_else(|| lookalike(units, index, own));
        is_changed |= replaced.is_some();
        written.push(replaced.unwrap_or(own));
        index += len;
    }
    if is_expression(units) {
        written.push(INVISIBLE_BREAK);
    }
    (written, is_changed)
}

/// `text` as a comment, which some story formats still look for code and links in.
pub(super) fn comment(text: &str) -> String {
    let mut written = String::from("<!-- ");
    let mut previous = None;
    for character in text.chars() {
        if matches!(
            (previous, character),
            (Some('-'), '-') | (Some('<'), '%') | (Some('['), '[')
        ) {
            written.push(' ');
        }
        written.push(character);
        previous = Some(character);
    }
    written.push_str(" -->");
    written
}

/// The arrow that a link would end its text at.
fn arrow(units: &[Unit], index: usize) -> Option<char> {
    match (character(units, index)?, character(units, index + 1)?) {
        ('-', '>') => Some('→'),
        ('<', '-') => Some('←'),
        _ => None,
    }
}

fn lookalike(units: &[Unit], index: usize, own: char) -> Option<char> {
    let next = character(units, index + 1);
    let is_repeated = is_repeated(units, index, own);
    match own {
        '[' | '{' => Some('('),
        ']' | '}' => Some(')'),
        '|' => Some('/'),
        '\n' | '\r' => Some(' '),
        '*' => Some('∗'),
        '_' => Some('＿'),
        '`' => Some('ˋ'),
        '<' if next
            .is_some_and(|next| next.is_alphabetic() || matches!(next, '/' | '<' | '%' | '!')) =>
        {
            Some('‹')
        }
        '$' if starts_variable(units, index) => Some('＄'),
        '&' if starts_entity(units, index) => Some('＆'),
        '\\' if next.is_some_and(|next| next.is_ascii_punctuation()) => Some('∖'),
        ':' if ends_macro_name(units, index) => Some('∶'),
        '\'' if is_repeated || is_after_variable(units, index) => Some('’'),
        '/' if is_repeated => Some('∕'),
        '~' if is_repeated => Some('∼'),
        '^' if is_repeated => Some('ˆ'),
        _ => None,
    }
}

/// Whether a story format could read this character as more than itself.
fn is_syntax(units: &[Unit], index: usize, own: char) -> bool {
    let next = character(units, index + 1);
    let is_repeated = is_repeated(units, index, own);
    let is_letter = |character: Option<char>| character.is_some_and(char::is_alphabetic);
    match own {
        '<' | '[' | '{' | '}' | '*' | '_' | '`' | '\\' | '|' => true,
        '&' => is_letter(next) || next == Some('#'),
        '$' => starts_variable(units, index),
        // `''`, `//`, `~~`, `^^`, `@@`, `==` and `"""` are markup, and `/*` and `/%` comments.
        // Two hyphens become a dash.
        '\'' | '~' | '^' | '@' | '=' | '"' | '-' if is_repeated => true,
        '/' => is_repeated || matches!(next, Some('*' | '%')),
        // A macro, as in `(set: …)`.
        '(' => starts_macro(&units[index + 1..]),
        // What follows a variable could name a part of it.
        '\'' | '.' if is_after_variable(units, index) => is_letter(next),
        _ if joins_variable(units, index) => true,
        // Web and email addresses become links.
        ':' if next == Some('/') => true,
        '@' => {
            is_letter(next)
                && index > 0
                && character(units, index - 1).is_some_and(char::is_alphanumeric)
        }
        '.' if ends_www(units, index) => true,
        // Four spaces before a line make it code.
        ' ' | '\t' => index == 0,
        '-' | '+' | '>' | '#' | '!' | '=' | ':' => is_line_start(units, index),
        '.' | ')' => is_list_number(units, index),
        _ => false,
    }
}

fn character(units: &[Unit], index: usize) -> Option<char> {
    match units.get(index)? {
        Unit::Character(character) => Some(*character),
        Unit::Variable(_) => None,
    }
}

fn is_after_variable(units: &[Unit], index: usize) -> bool {
    index > 0 && matches!(units[index - 1], Unit::Variable(_))
}

fn is_repeated(units: &[Unit], index: usize, own: char) -> bool {
    let previous = index
        .checked_sub(1)
        .and_then(|index| character(units, index));
    previous == Some(own) || character(units, index + 1) == Some(own)
}

/// Whether what's here would become part of the name of the variable before it.
fn joins_variable(units: &[Unit], index: usize) -> bool {
    is_after_variable(units, index)
        && character(units, index).is_none_or(|own| own.is_alphanumeric() || own == '_')
}

/// Whether what follows a `$` makes it a variable.
fn starts_variable(units: &[Unit], index: usize) -> bool {
    match units.get(index + 1) {
        Some(Unit::Character(next)) => next.is_alphabetic() || matches!(next, '$' | '_'),
        Some(Unit::Variable(_)) => true,
        None => false,
    }
}

fn starts_entity(units: &[Unit], index: usize) -> bool {
    let name = (index + 1..)
        .map_while(|index| character(units, index))
        .take_while(|character| character.is_ascii_alphanumeric() || *character == '#')
        .count();
    name > 0 && character(units, index + 1 + name) == Some(';')
}

fn ends_www(units: &[Unit], index: usize) -> bool {
    index >= 3 && (index - 3..index).all(|index| character(units, index) == Some('w'))
}

/// Whether SugarCube could work out the whole of a link's text, as it does `"No"` or `1/2`.
fn is_expression(units: &[Unit]) -> bool {
    let is_quoted = matches!(character(units, 0), Some('"' | '\''));
    let mut characters = (0..units.len()).map(|index| character(units, index));
    let is_sum = characters.all(|character| character.is_some_and(|own| !own.is_alphabetic()))
        && (0..units.len())
            .any(|index| character(units, index).is_some_and(|own| own.is_ascii_digit()));
    is_quoted || is_sum
}

fn is_macro_name(unit: &Unit) -> bool {
    match unit {
        Unit::Character(character) => character.is_alphanumeric() || matches!(character, '-' | '_'),
        Unit::Variable(_) => true,
    }
}

fn starts_macro(units: &[Unit]) -> bool {
    let name = units.iter().take_while(|unit| is_macro_name(unit)).count();
    name > 0 && character(units, name) == Some(':')
}

/// Whether the name of a macro is before this character. A link's other brackets become round.
fn ends_macro_name(units: &[Unit], index: usize) -> bool {
    let before = &units[..index];
    let name = before
        .iter()
        .rev()
        .take_while(|unit| is_macro_name(unit))
        .count();
    let bracket = before.iter().rev().nth(name);
    name > 0 && matches!(bracket, Some(Unit::Character('(' | '[' | '{')))
}

fn line_before(units: &[Unit], index: usize) -> Range<usize> {
    let start = units[..index]
        .iter()
        .rposition(|unit| matches!(unit, Unit::Character('\n' | '\r')))
        .map_or(0, |line_break| line_break + 1);
    start..index
}

fn is_line_start(units: &[Unit], index: usize) -> bool {
    line_before(units, index).all(|index| character(units, index).is_some_and(char::is_whitespace))
}

/// Whether what's before this character on its line is a number, which could start a list.
fn is_list_number(units: &[Unit], index: usize) -> bool {
    let mut before = line_before(units, index)
        .map(|index| character(units, index))
        .skip_while(|character| character.is_some_and(char::is_whitespace))
        .peekable();
    before.peek().is_some()
        && before.all(|character| character.is_some_and(|character| character.is_ascii_digit()))
}

#[cfg(test)]
mod tests;
