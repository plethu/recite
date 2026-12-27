//! What a line that's left to convert says.
use std::borrow::Cow;

use super::content::{Bullet, bullets, conditions, content, label};
use super::expression::Expressions;
use super::lines::lines;
use super::scan::{condition, find, unclosed};
use super::story::{Scope, Story};
use super::text::{Wording, Words, hashtags};
use crate::names::TakenNames;
use crate::script::Spoken;
use crate::script::text::Tags;
const DECLARATIONS: [&str; 6] = ["VAR ", "CONST ", "LIST ", "EXTERNAL ", "INCLUDE ", "TODO:"];

pub(super) fn spoken(line: &str) -> Option<Spoken<'_>> {
    let read = lines(line).into_iter().next()?;
    let (is_choice, text) = match bullets(read.text) {
        Some((bullet, _, rest)) => (bullet != Bullet::Gather, label(rest).1),
        None => (false, read.text),
    };
    let text = if is_choice {
        conditions(text).1
    } else {
        after_condition(read.text, text)
    };
    let is_logic = text.starts_with(['~', '=', '}', '#']) || text.starts_with("<-");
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
    let tags = hashtags(before.tags)
        .into_iter()
        .chain(hashtags(inner.tags));
    let tags = tags.collect::<Vec<_>>();
    let value = |key: &str| {
        let tag = tags.iter().find(|tag| tag.key == key);
        tag.map(|tag| tag.value.clone())
    };
    let story = Story::new(&[], &mut TakenNames::default());
    let words = Words {
        expressions: Expressions {
            story: &story,
            scope: Scope::default(),
        },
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
        id: value("id"),
        original,
        text,
    })
}

/// What `text` says after the condition of a branch, which can start or be all of `line`.
fn after_condition<'a>(line: &str, text: &'a str) -> &'a str {
    let inner = match text.strip_prefix('{') {
        Some(inner) if unclosed(text) == Some(0) => inner,
        None if line.starts_with('-') => text,
        _ => return text,
    };
    condition(inner).map_or(inner, |(_, rest)| rest).trim()
}
