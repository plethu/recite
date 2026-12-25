//! Dialogue text, tags and strings as Ink reads them.
use std::ops::Range;

use crate::export::pieces::{Piece, pieces};

/// What Ink can't carry from a text, with where it is in the text.
#[derive(Debug, Eq, PartialEq)]
pub(super) struct Loss {
    pub(super) detail: String,
    pub(super) bytes: Range<usize>,
}

const LINE_BREAK: &str = "Ink shows this line break as a space.";
pub(super) const SPACES: &str = "Ink leaves out extra spaces.";
const TAB: &str = "Ink shows a tab as a space.";

/// Where a text is written, which decides what needs an escape.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Place {
    Line,
    /// Between a choice's brackets.
    Choice,
    /// After a choice's brackets, for what's shown once it's picked.
    Echo,
}

/// How a project's names are written.
pub(super) trait Project {
    fn declares_tag(&self, name: &str) -> bool;
    /// Whether this is the first of the project's tags with this name.
    fn is_new_tag(&mut self, name: &str) -> bool;
    /// The variable that holds placeholder `name`.
    fn placeholder(&mut self, name: &str) -> String;
}

pub(super) struct Written {
    pub(super) text: String,
    pub(super) losses: Vec<Loss>,
}

/// `text` as the text of a line, a choice or one form of a plural.
pub(super) fn dialogue(text: &str, place: Place, project: &mut impl Project) -> Written {
    let mut written = String::new();
    let mut losses = Vec::new();
    let mut lose = |detail: &str, bytes: Range<usize>| {
        losses.push(Loss {
            detail: detail.to_owned(),
            bytes,
        });
    };
    if needs_escape(text, place) {
        written.push('\\');
    }
    let pieces = pieces(text, |name| project.declares_tag(name)).collect::<Vec<_>>();
    // Ink drops spaces at the start, so one there is already extra.
    let mut spaces = 1;
    for (bytes, piece) in pieces {
        match piece {
            Piece::Placeholder(name) => {
                written.extend(["{", &project.placeholder(name), "}"]);
                spaces = 0;
            }
            Piece::Tag(tag) => {
                if project.is_new_tag(tag.name) {
                    let detail =
                        format!("Ink treats the markup tag `[{}]` as plain text.", tag.name);
                    lose(&detail, bytes.clone());
                }
                for character in text[bytes].chars() {
                    literal(&mut written, character, place);
                }
                spaces = 0;
            }
            Piece::Character('\n' | '\r') => {
                lose(LINE_BREAK, bytes);
                written.push(' ');
                spaces = 1;
            }
            Piece::Character(character @ (' ' | '\t')) => {
                spaces += 1;
                if spaces == 2 {
                    lose(SPACES, bytes);
                } else if character == '\t' {
                    lose(TAB, bytes);
                }
                written.push(character);
            }
            Piece::Character(character) => {
                literal(&mut written, character, place);
                spaces = 0;
            }
        }
    }
    Written {
        text: written,
        losses,
    }
}

/// `text` as a tag, with the `#`, if Ink can hold it.
pub(super) fn tag(key: &str, value: &str, place: Place) -> Option<String> {
    if value.contains(['\n', '\r']) {
        return None;
    }
    let mut tag = String::from("#");
    for character in key.chars().chain([':']).chain(value.chars()) {
        literal(&mut tag, character, place);
    }
    Some(tag)
}

/// Whether Ink would drop some of the spaces in a tag's value.
pub(super) fn has_extra_spaces(value: &str) -> bool {
    value.trim() != value || value.contains('\t') || value.contains("  ")
}

/// `text` as a string in an expression.
pub(super) fn string(text: &str) -> String {
    let mut string = String::from("\"");
    if needs_escape(text, Place::Choice) {
        string.push('\\');
    }
    for character in text.chars() {
        match character {
            '"' => string.push_str("\\\""),
            '\n' | '\r' => string.push(' '),
            _ => literal(&mut string, character, Place::Line),
        }
    }
    string.push('"');
    string
}

/// A number in an expression. Ink reads one without a point as a whole one, has no exponents, and
/// can't read many digits before a point.
pub(super) fn float(number: &str) -> String {
    const DIGITS: usize = 9;
    let (sign, digits) = match number.strip_prefix('-') {
        Some(digits) => ("-", digits),
        None => ("", number),
    };
    let (whole, fraction) = digits.split_once('.').unwrap_or((digits, "0"));
    let Some((kept, mut rest)) = whole.split_at_checked(DIGITS) else {
        return format!("{sign}{whole}.{fraction}");
    };
    let mut float = format!("{sign}{kept}.0");
    while !rest.is_empty() {
        let (tens, after) = rest.split_at(rest.len().min(DIGITS));
        float.extend([" * 1", &"0".repeat(tens.len()), ".0"]);
        rest = after;
    }
    float
}

/// Whether Ink would read the start of `text` as something else, or skip it. It looks past spaces
/// for a statement, and reads `~` as one everywhere.
fn needs_escape(text: &str, place: Place) -> bool {
    text.starts_with(char::is_whitespace)
        || text.starts_with('~')
        || (place != Place::Choice && reads_as_statement(text))
}

fn reads_as_statement(text: &str) -> bool {
    const WORDS: [&str; 6] = ["CONST", "EXTERNAL", "INCLUDE", "LIST", "TODO", "VAR"];
    text.starts_with(['*', '+', '-', '=', '(']) || WORDS.iter().any(|word| text.starts_with(word))
}

/// Writes one character of text, escaped where Ink would read it as something else.
fn literal(text: &mut String, character: char, place: Place) {
    let escaped = match character {
        '\\' | '{' | '}' | '|' | '#' => true,
        '[' | ']' => place != Place::Line,
        // `->` and `<-` divert, `<>` joins lines, and `//` and `/*` start comments.
        '>' => text.ends_with(['-', '<']),
        '-' => text.ends_with('<'),
        '/' | '*' => text.ends_with('/'),
        _ => false,
    };
    if escaped {
        text.push('\\');
    }
    text.push(character);
}

#[cfg(test)]
mod tests;
