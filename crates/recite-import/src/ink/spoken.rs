//! What a line that's left to convert says.
use super::content::{bullets, conditions, content, label};
use super::expression::Expressions;
use super::lines::lines;
use super::scan::{condition, find, unclosed};
use super::story::{Scope, Story};
use super::text::{Wording, Words, hashtags};
use crate::names::TakenNames;
use crate::script::Spoken;
use crate::script::text::Tags;

pub(super) fn spoken(line: &str) -> Option<Spoken<'_>> {
    let mut text = lines(line).first()?.text;
    let is_choice = !matches!(
        bullets(text),
        None | Some((super::content::Bullet::Gather, ..))
    );
    if let Some((_, _, rest)) = bullets(text) {
        let (_, rest) = label(rest);
        text = rest;
    }
    if is_choice {
        (_, text) = conditions(text);
    } else {
        text = text.trim_prefix('{').trim_start();
        // The start of a branch can have text after its condition.
        if unclosed(text).is_none()
            && line.trim_start().starts_with(['{', '-'])
            && !line.contains('}')
            && let Some((_, rest)) = condition(text)
        {
            text = rest.trim();
        }
    }
    let is_logic = text.starts_with(['~', '=', '}', '#']) || text.starts_with("<-");
    let is_declaration = ["VAR ", "CONST ", "LIST ", "EXTERNAL ", "INCLUDE ", "TODO:"]
        .iter()
        .any(|word| text.starts_with(word));
    if is_logic || is_declaration {
        return None;
    }
    let (before, bracketed) = match is_choice {
        true => text.split_at(find(text, |rest| rest.starts_with('['))),
        false => (text, ""),
    };
    let inner = bracketed.trim_prefix('[');
    let inner = &inner[..find(inner, |rest| rest.starts_with(']'))];
    let (before, inner) = (content(before), content(inner));
    let original = if inner.text.is_empty() {
        before.text
    } else {
        inner.text
    };
    if original.is_empty() {
        return None;
    }
    let tags = hashtags(before.tags)
        .into_iter()
        .chain(hashtags(inner.tags));
    let tags = tags.collect::<Vec<_>>();
    let value = |key: &str| {
        tags.iter()
            .find(|tag| tag.key == key)
            .map(|tag| tag.value.clone())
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
        Ok(Wording::Always(mut text)) => {
            text.speaker = value("speaker").map(|speaker| speaker.into_owned());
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
