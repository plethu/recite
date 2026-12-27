//! What a line that's left to convert says.
use std::borrow::Cow;

use super::content::{Braced, Bullet, bullets, conditions, content, label, read_braces};
use super::lines::{Line, lines};
use super::scan::{braced, condition, find, unclosed};
use super::text::{Wording, Words, hashtags};
use crate::script::Spoken;
use crate::script::syntax::{Hashtag, SourceLine};
use crate::script::text::Tags;

const DECLARATIONS: [&str; 6] = ["VAR ", "CONST ", "LIST ", "EXTERNAL ", "INCLUDE ", "TODO:"];

pub(super) fn spoken<'a>(left: &[SourceLine<'a>]) -> Vec<Spoken<'a>> {
    let mut spoken = Vec::new();
    // Tags on lines of their own go with the next text.
    let mut waiting = Vec::new();
    for at in left {
        let Some(read) = lines(at.text).into_iter().next() else {
            continue;
        };
        if read.text.starts_with('#') {
            waiting.append(&mut hashtags(read.text));
        } else if let Some(said) = line(*at, &read, &waiting) {
            waiting.clear();
            spoken.push(said);
        }
    }
    spoken
}

fn line<'a>(at: SourceLine<'a>, read: &Line<'a>, waiting: &[Hashtag<'a>]) -> Option<Spoken<'a>> {
    let (is_choice, text) = match bullets(read.text) {
        Some((bullet, _, rest)) => (bullet != Bullet::Gather, label(rest).1),
        None => (false, read.text),
    };
    let text = if is_choice {
        conditions(text).1
    } else {
        after_condition(read.text, text)
    };
    let is_logic = text.starts_with(['~', '=', '}']) || text.starts_with("<-");
    if is_logic || DECLARATIONS.iter().any(|word| text.starts_with(word)) {
        return None;
    }
    let bracket = if is_choice {
        find(text, |rest| rest.starts_with('['))
    } else {
        text.len()
    };
    let (before, bracketed) = text.split_at(bracket);
    let inner = bracketed.trim_prefix('[');
    let inner = &inner[..find(inner, |rest| rest.starts_with(']'))];
    let (before, inner) = (content(before), content(inner));
    let original = match (before.text.trim(), inner.text.trim()) {
        ("", "") => return None,
        (before, "") => before,
        ("", inner) => inner,
        _ => text,
    };
    let mut tags = hashtags(before.tags);
    tags.append(&mut hashtags(inner.tags));
    tags.extend_from_slice(waiting);
    let value = |key: &str| {
        let tag = tags.iter().find(|tag| tag.key == key);
        tag.map(|tag| tag.value.clone())
    };
    let words = Words {
        expressions: None,
        tags: &Tags::default(),
    };
    let text = match words.wording(&[before.text, inner.text]) {
        Ok(Wording::Always(mut text)) if !read.is_split => {
            text.speaker = value("speaker").map(Cow::into_owned);
            Some(text)
        }
        _ => None,
    };
    Some(Spoken {
        at,
        id: value("id"),
        original,
        text,
    })
}

/// What `text` says after the condition of a branch, which can start or be all of `line`.
fn after_condition<'a>(line: &str, text: &'a str) -> &'a str {
    if let Some((inner, "")) = braced(text)
        && let Braced::Either {
            met,
            otherwise: None,
            ..
        } = read_braces(inner)
    {
        return met.trim();
    }
    let inner = match text.strip_prefix('{') {
        Some(inner) if unclosed(text) == Some(0) => inner,
        None if line.starts_with('-') => text,
        _ => return text,
    };
    condition(inner).map_or(inner, |(_, rest)| rest).trim()
}
