//! A Twee file's passages, before anything reads what they say.
use std::borrow::Cow;

use super::scan::unescaped;
use crate::script::syntax::SourceLine;

#[derive(Clone)]
pub(super) struct Passage<'a> {
    pub(super) at: SourceLine<'a>,
    pub(super) title: Cow<'a, str>,
    pub(super) tags: Vec<Cow<'a, str>>,
    pub(super) body: Body<'a>,
}

/// Text, and the line that each part of it is on.
#[derive(Clone)]
pub(super) struct Body<'a> {
    pub(super) text: &'a str,
    /// Where each of `lines` starts in `text`.
    starts: Vec<usize>,
    pub(super) lines: Vec<SourceLine<'a>>,
    /// Where the text is when it has no lines.
    header: SourceLine<'a>,
}

impl<'a> Body<'a> {
    /// `text` that's part of the line at `at`.
    pub(super) const fn within(at: SourceLine<'a>, text: &'a str) -> Self {
        Self {
            text,
            starts: Vec::new(),
            lines: Vec::new(),
            header: at,
        }
    }

    pub(super) fn line(&self, offset: usize) -> SourceLine<'a> {
        let after = self.starts.partition_point(|start| *start <= offset);
        let line = after.checked_sub(1).and_then(|index| self.lines.get(index));
        line.copied().unwrap_or(self.header)
    }
}

/// The passages in `source`, and the first line with any text that's before them.
pub(super) fn passages(source: &str) -> (Vec<Passage<'_>>, Option<SourceLine<'_>>) {
    let mut passages: Vec<Passage<'_>> = Vec::new();
    let mut outside = None;
    let mut offset = 0;
    let mut start = 0;
    for (index, line) in source.split_inclusive('\n').enumerate() {
        let at = SourceLine {
            line_number: index + 1,
            text: line.trim_end_matches(['\n', '\r']),
        };
        let end = offset + line.len();
        if let Some(header) = at.text.strip_prefix("::") {
            let (title, tags) = read_header(header);
            passages.push(Passage {
                at,
                title,
                tags,
                body: Body::within(at, ""),
            });
            start = end;
        } else if let Some(Passage { body, .. }) = passages.last_mut() {
            body.starts.push(offset - start);
            body.lines.push(at);
            body.text = &source[start..end];
        } else if !at.text.trim().is_empty() {
            outside.get_or_insert(at);
        }
        offset = end;
    }
    (passages, outside)
}

/// A header's title and tags. What Twine keeps about the passage's place on its map is left out.
fn read_header(header: &str) -> (Cow<'_, str>, Vec<Cow<'_, str>>) {
    let end = unescaped_at(header, &['[', '{']);
    let (title, rest) = header.split_at(end);
    let tags = rest
        .strip_prefix('[')
        .map_or("", |tags| &tags[..unescaped_at(tags, &[']'])]);
    let tags = tags.split_whitespace().map(unescaped).collect();
    (unescaped(title.trim()), tags)
}

/// Where the first of `characters` is without a backslash before it, or the end of `text`.
fn unescaped_at(text: &str, characters: &[char]) -> usize {
    let mut is_escaped = false;
    for (offset, character) in text.char_indices() {
        if !is_escaped && characters.contains(&character) {
            return offset;
        }
        is_escaped = character == '\\' && !is_escaped;
    }
    text.len()
}
