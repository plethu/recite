//! Finding tags in text.

use std::collections::BTreeSet;
use std::ops::Range;
use std::sync::Arc;

use super::{MarkupTagKind, MarkupUnbalancedKind, MarkupValidationIssue};
use crate::lexical::is_name_continue;
use crate::schema::ProjectSchema;

const ZERO_WIDTH_JOINERS: [char; 2] = ['\u{200c}', '\u{200d}'];

/// Whether brackets around `name` are a tag, given the names the schema declares.
///
/// An ASCII name always is, so a misspelled one is reported. In other scripts, brackets are common
/// punctuation: `[注]` opens a note in Japanese, so the name has to be declared.
#[must_use]
pub fn is_tag(name: &str, declared: impl Fn(&str) -> bool) -> bool {
    name.is_ascii() || declared(name)
}

/// The tags a schema declares whose names aren't ASCII, for text that is read without the schema.
#[derive(Clone, Debug, Default, Eq, Hash, PartialEq)]
pub struct DeclaredTags(Option<Arc<BTreeSet<String>>>);

impl DeclaredTags {
    #[must_use]
    pub fn contains(&self, name: &str) -> bool {
        self.0.as_ref().is_some_and(|names| names.contains(name))
    }
}

impl From<&ProjectSchema> for DeclaredTags {
    fn from(schema: &ProjectSchema) -> Self {
        let names = schema.markup.keys().filter(|name| !name.is_ascii());
        let names = names.cloned().collect::<BTreeSet<_>>();
        Self((!names.is_empty()).then(|| Arc::new(names)))
    }
}

/// Whether `character` can be part of a tag's name.
#[must_use]
pub fn is_tag_name_char(character: char) -> bool {
    character != '.' && is_name_continue(character) || ZERO_WIDTH_JOINERS.contains(&character)
}

#[derive(Clone, Debug)]
pub(super) struct ParsedTag {
    pub(super) name: String,
    pub(super) kind: MarkupTagKind,
    pub(super) attributes: String,
    pub(super) span: Range<usize>,
}

pub(super) struct ParsedTags {
    pub(super) tags: Vec<ParsedTag>,
    pub(super) issue: Option<MarkupValidationIssue>,
}

/// The tags in `source`, by the rule of [`is_tag`].
pub(super) fn parse_tags(source: &str, declared: impl Fn(&str) -> bool) -> ParsedTags {
    let mut parsed = all_tags(source);
    parsed.tags.retain(|tag| is_tag(&tag.name, &declared));
    parsed
}

/// Every pair of brackets in `source` that starts with a name, whether or not it's a tag.
pub(super) fn all_tags(source: &str) -> ParsedTags {
    let mut tags = Vec::new();
    let mut offset = 0;
    let mut issue = None;
    while let Some(open) = find_unescaped(source, '[', offset) {
        let Some(close) = closing_bracket(&source[open..]).map(|close| open + close) else {
            issue = Some(MarkupValidationIssue::UnbalancedTag {
                tag: "[".to_owned(),
                span: open..open + 1,
                kind: MarkupUnbalancedKind::MissingClosingBracket,
                related_opening: None,
            });
            break;
        };
        offset = close + 1;
        let inner = source[open + 1..close].trim_start();
        let (kind, inner) = match inner.strip_prefix('/') {
            Some(name) => (MarkupTagKind::Close, name.trim_start()),
            None => (MarkupTagKind::Open, inner),
        };
        let name_len = inner
            .find(|character| !is_tag_name_char(character))
            .unwrap_or(inner.len());
        if name_len == 0 {
            continue;
        }
        let name_start = close - inner.len();
        tags.push(ParsedTag {
            name: inner[..name_len].to_owned(),
            kind,
            attributes: inner[name_len..].trim().to_owned(),
            span: name_start..name_start + name_len,
        });
    }
    ParsedTags { tags, issue }
}

/// Where the bracket that closes the one at the start of `text` is.
#[must_use]
pub fn closing_bracket(text: &str) -> Option<usize> {
    find_unescaped(text, ']', 1)
}

fn find_unescaped(source: &str, bracket: char, start: usize) -> Option<usize> {
    source[start..]
        .match_indices(bracket)
        .map(|(index, _)| start + index)
        .find(|index| !source[..*index].ends_with('\\'))
}
