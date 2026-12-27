//! A line's tags, and those on lines of their own, which go with the next line that's said.
use std::borrow::Cow;

use super::convert::Converter;
use super::said::ID;
use super::scan::{find, unescaped};
use super::syntax::{Asks, Branch as InkBranch, Flow, Item, ItemKind};
use super::together::After;
use crate::script::syntax::{Branch, Hashtag, Problem, SourceLine};

pub(super) type Waiting<'a> = (SourceLine<'a>, Hashtag<'a>);

impl<'a> Converter<'_, '_, 'a> {
    /// Converts the first of each branch's items, as many as `count` says. Whichever branch plays,
    /// its first line has the tags that are waiting.
    pub(super) fn branches(
        &mut self,
        branches: &[InkBranch<'a>],
        count: impl Fn(&[Item<'a>]) -> usize,
        after: After,
    ) -> Vec<Branch<'a>> {
        let mut tags = std::mem::take(&mut self.waiting);
        let mut is_used = false;
        let mut is_always_used = branches
            .iter()
            .any(|branch| matches!(branch.asks, Asks::Nothing));
        let mut converted = Vec::with_capacity(branches.len());
        for branch in branches {
            let at = branch.items.first().map_or(branch.at, |item| item.at);
            self.waiting = tags.iter().map(|(_, tag)| (at, tag.clone())).collect();
            let body = self.items(&branch.items[..count(&branch.items)], after);
            let is_unused = self.waiting.len() >= tags.len()
                && self
                    .waiting
                    .iter()
                    .zip(&tags)
                    .all(|(left, tag)| left.1 == tag.1);
            if is_unused {
                self.waiting.drain(..tags.len());
                is_always_used = false;
            } else {
                is_used = true;
                // Only one line can have an ID.
                tags.retain(|(_, tag)| tag.key != ID);
            }
            self.leave_out_waiting();
            converted.push(Branch {
                at: branch.at,
                condition: self.asked(branch.asks),
                body,
            });
        }
        if !is_used {
            self.waiting = tags;
        } else if !is_always_used {
            for (at, tag) in tags {
                let detail = format!(
                    "Recite only adds `#{}` to the lines in the braces below. If the line after them \
                     needs it, add it there too.",
                    tag.written
                );
                self.shared.losses.push(Problem::new(at, detail));
            }
        }
        converted
    }

    /// Reports the tags in `flow`, which has nothing else and so no block of its own.
    pub(super) fn passed(&mut self, flow: &Flow<'a>) {
        for item in &flow.items {
            if let ItemKind::Tags(source) = item.kind {
                let tags = hashtags(source).into_iter();
                self.waiting.extend(tags.map(|tag| (item.at, tag)));
            }
        }
        self.leave_out_waiting();
    }

    /// The first tag that's waiting for a line.
    pub(super) fn first_tag(&self) -> Option<SourceLine<'a>> {
        self.waiting.first().map(|(at, _)| *at)
    }

    /// The first line of a statement at `at`, which can have used the tags that were waiting.
    pub(super) fn start(
        &self,
        tagged: Option<SourceLine<'a>>,
        at: SourceLine<'a>,
    ) -> SourceLine<'a> {
        tagged.filter(|_| self.waiting.is_empty()).unwrap_or(at)
    }

    /// Reports the tags that no line is left for.
    pub(super) fn leave_out_waiting(&mut self) {
        for (at, tag) in std::mem::take(&mut self.waiting) {
            self.left_out(at, &tag);
        }
    }

    pub(super) fn left_out(&mut self, at: SourceLine<'a>, tag: &Hashtag<'a>) {
        let detail = format!(
            "Recite leaves out `#{}`. Put it at the end of a line to keep it.",
            tag.written
        );
        self.shared.losses.push(Problem::new(at, detail));
    }
}

/// The tags in `source`, which starts with a `#`.
pub(super) fn hashtags(source: &str) -> Vec<Hashtag<'_>> {
    let mut hashtags = Vec::new();
    let mut rest = source;
    while let Some(tag) = rest.strip_prefix('#') {
        let end = find(tag, |rest| rest.starts_with('#'));
        let written = tag[..end].trim();
        rest = &tag[end..];
        if written.is_empty() {
            continue;
        }
        let (key, value) = match written.split_once(':') {
            Some((key, value)) => (key.trim(), value.trim()),
            None => (written, "true"),
        };
        // What braces show can change, and metadata can't.
        let is_fixed = find(written, |rest| rest.starts_with('{')) == written.len();
        hashtags.push(Hashtag {
            key: if is_fixed {
                unescaped(key).into()
            } else {
                Cow::Borrowed("")
            },
            value: unescaped(value).into(),
            written,
        });
    }
    hashtags
}
