//! Dialogue text as its placeholders, its tags and the characters between them.
use std::ops::Range;

use recite_core::escaped_literal;
use recite_core::markup::{closing_bracket, is_tag, is_tag_name_char};

pub(super) enum Piece<'a> {
    /// A character of the text, once any escape is read.
    Character(char),
    Placeholder(&'a str),
    Tag(Tag<'a>),
}

/// Each piece of `text` with where it is. `declared` tells a tag from brackets that are text.
pub(super) fn pieces<'a>(
    text: &'a str,
    declared: impl Fn(&str) -> bool,
) -> impl Iterator<Item = (Range<usize>, Piece<'a>)> {
    let mut at = 0;
    std::iter::from_fn(move || {
        let rest = &text[at..];
        let character = rest.chars().next()?;
        let (len, piece) = if let Some(escaped) = escaped_literal(rest) {
            let len = character.len_utf8() + escaped.len_utf8();
            (len, Piece::Character(escaped))
        } else if character == '{'
            && let Some(end) = rest.find('}')
        {
            (end + 1, Piece::Placeholder(&rest[1..end]))
        } else if let Some(tag) = Tag::at(rest, &declared) {
            (tag.len, Piece::Tag(tag))
        } else {
            (character.len_utf8(), Piece::Character(character))
        };
        let start = at;
        at += len;
        Some((start..at, piece))
    })
}

pub(super) struct Tag<'a> {
    pub(super) name: &'a str,
    pub(super) closes: bool,
    /// What follows the name.
    pub(super) attributes: &'a str,
    pub(super) len: usize,
}

impl<'a> Tag<'a> {
    pub(super) fn at(text: &'a str, declared: impl Fn(&str) -> bool) -> Option<Self> {
        if !text.starts_with('[') {
            return None;
        }
        let close = closing_bracket(text)?;
        let inner = text[1..close].trim_start();
        let (closes, inner) = match inner.strip_prefix('/') {
            Some(name) => (true, name.trim_start()),
            None => (false, inner),
        };
        let name_len = inner
            .find(|character| !is_tag_name_char(character))
            .unwrap_or(inner.len());
        let name = &inner[..name_len];
        (name_len > 0 && is_tag(name, declared)).then_some(Self {
            name,
            closes,
            attributes: inner[name_len..].trim(),
            len: close + 1,
        })
    }

    /// Whether `after`, the text that follows, closes this tag.
    pub(super) fn is_closed_in(&self, after: &str, declared: impl Fn(&str) -> bool) -> bool {
        let mut open = 1_usize;
        for (index, _) in after.match_indices('[') {
            if after[..index].ends_with('\\') {
                continue;
            }
            let Some(tag) = Tag::at(&after[index..], &declared) else {
                continue;
            };
            if tag.name != self.name {
                continue;
            }
            if tag.closes {
                open -= 1;
            } else {
                open += 1;
            }
            if open == 0 {
                return true;
            }
        }
        false
    }
}
