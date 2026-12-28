//! What a line that's left to convert says.
use std::borrow::Cow;

use super::scan::{expression_len, text_end};
use super::text;
use crate::script::Spoken;
use crate::script::syntax::SourceLine;
use crate::script::text::Tags;

pub(super) fn spoken<'a>(left: &[SourceLine<'a>]) -> Vec<Spoken<'a>> {
    left.iter().filter_map(|at| said(*at)).collect()
}

pub(super) fn said(at: SourceLine<'_>) -> Option<Spoken<'_>> {
    let line = at.text.trim();
    if line.is_empty() || line.starts_with("//") || line.starts_with("<<") {
        return None;
    }
    let option = line.strip_prefix("->").or_else(|| line.strip_prefix("=>"));
    let line = option.unwrap_or(line).trim_start();
    let (original, after) = line.split_at(text_end(line));
    let original = original.trim_end();
    let tags = after.split("//").next().unwrap_or_default();
    let id = tags
        .split(|character: char| character == '#' || character.is_whitespace())
        .find_map(|tag| tag.strip_prefix("line:"))
        .map(Cow::Borrowed);
    let tags = Tags::default();
    let text = text::read(original, &tags)
        .or_else(|_| text::read(&with_variables(original), &tags))
        .ok();
    Some(Spoken {
        at,
        id,
        original,
        text,
    })
}

/// `text` with a variable for each expression, which Recite can read wherever it can't work the
/// expression out.
fn with_variables(text: &str) -> String {
    let mut written = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(character) = rest.chars().next() {
        let len = match character {
            '{' => {
                written.push_str("{$value}");
                rest = &rest[expression_len(rest)..];
                continue;
            }
            '\\' => 1 + rest[1..].chars().next().map_or(0, char::len_utf8),
            _ => character.len_utf8(),
        };
        written.push_str(&rest[..len]);
        rest = &rest[len..];
    }
    written
}
