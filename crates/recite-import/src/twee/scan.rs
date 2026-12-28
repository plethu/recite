//! Where the parts of a macro start and end.
use std::borrow::Cow;

use super::expression::tokens;
use crate::script::expression::{Literal, Token};

/// How long the variable at the start of `text` is, with its sigil and any properties.
pub(super) fn variable_len(text: &str) -> Option<usize> {
    let name = text.strip_prefix(['$', '_'])?;
    let mut len = 1 + name_len(name)?;
    while let Some(property) = text[len..].strip_prefix('.')
        && let Some(property_len) = name_len(property)
    {
        len += 1 + property_len;
    }
    let index = &text[len..];
    if index.starts_with('[')
        && !index.starts_with("[[")
        && let Some(end) = index.find(']')
    {
        len += end + 1;
    }
    Some(len)
}

/// How long the name at the start of `text` is.
pub(super) fn name_len(text: &str) -> Option<usize> {
    let is_name = |character: char| character.is_alphanumeric() || character == '_';
    let end = text.find(|character| !is_name(character));
    let len = end.unwrap_or(text.len());
    let first = text.chars().next()?;
    (len > 0 && !first.is_numeric()).then_some(len)
}

/// The parts of `text` between `separators` that aren't in quotes or brackets.
pub(super) fn parts<'a>(text: &'a str, separators: &[char]) -> Vec<&'a str> {
    let mut parts = Vec::new();
    let mut rest = text;
    loop {
        let end = outside(rest, |inner| inner.starts_with(separators));
        parts.push(rest[..end.unwrap_or(rest.len())].trim());
        match end {
            Some(end) => rest = &rest[end + 1..],
            None => break,
        }
    }
    parts.retain(|part| !part.is_empty());
    parts
}

/// Where the first part of `text` that `is_wanted` starts, outside quotes and brackets.
pub(super) fn outside(text: &str, is_wanted: impl Fn(&str) -> bool) -> Option<usize> {
    let mut depth = 0_usize;
    let mut quote = None;
    let mut is_escaped = false;
    let mut before = ' ';
    for (offset, character) in text.char_indices() {
        // An apostrophe after a word is Harlowe's `'s`.
        let is_quote =
            matches!(character, '"' | '`') || character == '\'' && !before.is_alphanumeric();
        match (quote, character) {
            _ if is_escaped => is_escaped = false,
            (Some(_), '\\') => is_escaped = true,
            (Some(open), _) => {
                if open == character {
                    quote = None;
                }
            }
            (None, _) if depth == 0 && is_wanted(&text[offset..]) => return Some(offset),
            (None, '(' | '[' | '{') => depth += 1,
            (None, ')' | ']' | '}') => depth = depth.saturating_sub(1),
            (None, _) if is_quote => quote = Some(character),
            _ => {}
        }
        before = character;
    }
    None
}

/// The text in the quotes that `text` starts with, and what follows them.
pub(super) fn quoted(text: &str) -> Option<(&str, &str)> {
    let quote = text.chars().next().filter(|quote| "\"'".contains(*quote))?;
    let inner = &text[1..];
    let mut is_escaped = false;
    let end = inner.find(|character| {
        let is_end = character == quote && !is_escaped;
        is_escaped = character == '\\' && !is_escaped;
        is_end
    })?;
    Some((&inner[..end], &inner[end + 1..]))
}

/// `text` without the backslashes that escape its characters.
pub(super) fn unescaped(text: &str) -> Cow<'_, str> {
    if !text.contains('\\') {
        return text.into();
    }
    let mut plain = String::with_capacity(text.len());
    let mut characters = text.chars();
    while let Some(character) = characters.next() {
        match character {
            '\\' => plain.extend(characters.next()),
            _ => plain.push(character),
        }
    }
    plain.into()
}

/// What a SugarCube macro is given.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Argument<'a> {
    Text(&'a str),
    /// The inside of `[[…]]`.
    Link(&'a str),
    Bare(&'a str),
}

impl<'a> Argument<'a> {
    pub(super) const fn text(&self) -> &'a str {
        match self {
            Self::Text(text) | Self::Link(text) | Self::Bare(text) => text,
        }
    }

    /// What this is in an expression, where a word on its own is text.
    pub(super) fn tokens(&self) -> Result<Vec<Token<'a>>, String> {
        let tokens = match self {
            Self::Bare(word) => tokens(word)?,
            Self::Text(text) | Self::Link(text) => return Ok(vec![Token::Text(unescaped(text))]),
        };
        Ok(match tokens.as_slice() {
            [Token::Name(word)] if !matches!(*word, "true" | "false") => {
                vec![Token::Text((*word).into())]
            }
            _ => tokens,
        })
    }

    pub(super) fn literal(&self) -> Result<Literal<'a>, String> {
        let word = match self {
            Self::Text(text) => return Ok(Literal::Text(unescaped(text))),
            Self::Link(link) => return Ok(Literal::Text((*link).into())),
            Self::Bare(word) => *word,
        };
        Ok(match word {
            "true" => Literal::Boolean(true),
            "false" => Literal::Boolean(false),
            _ if word.starts_with(['$', '_', '`']) => {
                return Err(format!(
                    "A function in Recite can't be given a variable. Your game can look up \
                     `{word}`."
                ));
            }
            _ if is_number(word) => Literal::Number(word.to_owned()),
            _ => Literal::Text(word.into()),
        })
    }
}

fn is_number(word: &str) -> bool {
    let digits = word.trim_prefix('-');
    let mut parts = digits.splitn(2, '.');
    parts.all(|part| !part.is_empty() && part.bytes().all(|digit| digit.is_ascii_digit()))
}

/// The arguments of a SugarCube macro, which have spaces between them.
pub(super) fn arguments(text: &str) -> Vec<Argument<'_>> {
    let mut arguments = Vec::new();
    let mut rest = text.trim_start();
    while !rest.is_empty() {
        let link = rest
            .strip_prefix("[[")
            .and_then(|rest| rest.split_once("]]"));
        let (argument, after) = if let Some((inner, after)) = quoted(rest) {
            (Argument::Text(inner), after)
        } else if let Some((inner, after)) = link {
            (Argument::Link(inner), after)
        } else {
            let end = outside(rest, |rest| rest.starts_with(char::is_whitespace));
            let (word, after) = rest.split_at(end.unwrap_or(rest.len()));
            (Argument::Bare(word), after)
        };
        arguments.push(argument);
        rest = after.trim_start();
    }
    arguments
}
