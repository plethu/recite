//! Which choices a story can come back to, where it matters that Ink only offers a `*` once.
use std::collections::{BTreeMap, BTreeSet};

use super::story::{Scope, Story};
use super::syntax::{Content, Divert, File, Item, ItemKind};

/// The ways through a story, between numbered points.
#[derive(Default)]
struct Paths<'s> {
    next: Vec<Vec<usize>>,
    places: BTreeMap<&'s str, usize>,
    /// The index of each choice, with where it's offered and where it leads.
    choices: Vec<(usize, usize, usize)>,
}

/// The index of each choice that can be offered again once it's chosen.
pub(super) fn repeated(files: &[File<'_>], story: &Story<'_>) -> BTreeSet<usize> {
    let mut paths = Paths::default();
    for (scope, flow) in files.iter().flat_map(File::flows) {
        let start = match story.place(Scope::default(), &scope.title()) {
            Some(title) => paths.place(title),
            None => paths.point(),
        };
        paths.items(story, scope, &flow.items, start);
    }
    let loops = paths.loops();
    let choices = paths.choices.iter();
    choices
        .filter(|(_, offered, chosen)| loops[*offered] == loops[*chosen])
        .map(|(index, ..)| *index)
        .collect()
}

impl<'s> Paths<'s> {
    fn point(&mut self) -> usize {
        self.next.push(Vec::new());
        self.next.len() - 1
    }

    fn place(&mut self, title: &'s str) -> usize {
        if let Some(point) = self.places.get(title) {
            return *point;
        }
        let point = self.point();
        self.places.insert(title, point);
        point
    }

    /// Follows `items` from `at`, and returns where they end.
    fn items(
        &mut self,
        story: &'s Story<'_>,
        scope: Scope<'_>,
        items: &[Item<'_>],
        mut at: usize,
    ) -> usize {
        for item in items {
            match &item.kind {
                ItemKind::Text(content) => at = self.divert(story, scope, content, at),
                ItemKind::Label(label) => {
                    if let Some(title) = story.place(scope, label) {
                        let label = self.place(title);
                        self.next[at].push(label);
                        at = label;
                    }
                }
                ItemKind::Choices(choices) => {
                    let offered = self.point();
                    self.next[at].push(offered);
                    let after = self.point();
                    for choice in choices {
                        let label = choice.label.and_then(|label| story.place(scope, label));
                        let chosen = match label {
                            Some(title) => self.place(title),
                            None => self.point(),
                        };
                        self.next[offered].push(chosen);
                        self.choices.push((choice.index, offered, chosen));
                        let mut end = chosen;
                        for content in [&choice.shared, &choice.said] {
                            end = self.divert(story, scope, content, end);
                        }
                        let end = self.items(story, scope, &choice.body, end);
                        self.next[end].push(after);
                    }
                    at = after;
                }
                ItemKind::Branches(branches) => {
                    let after = self.point();
                    self.next[at].push(after);
                    for branch in branches {
                        let start = self.point();
                        self.next[at].push(start);
                        let end = self.items(story, scope, &branch.items, start);
                        self.next[end].push(after);
                    }
                    at = after;
                }
                _ => {}
            }
        }
        at
    }

    fn divert(
        &mut self,
        story: &'s Story<'_>,
        scope: Scope<'_>,
        content: &Content<'_>,
        at: usize,
    ) -> usize {
        let target = match content.divert {
            None => return at,
            Some(Divert::Unsupported { ends: false, .. }) => return at,
            Some(Divert::To(target)) => story.place(scope, target),
            Some(Divert::End | Divert::Unsupported { .. }) => None,
        };
        if let Some(title) = target {
            let target = self.place(title);
            self.next[at].push(target);
        }
        self.point()
    }

    /// A number for each point, which two points share when each leads to the other.
    fn loops(&self) -> Vec<usize> {
        let mut before = vec![Vec::new(); self.next.len()];
        for (from, next) in self.next.iter().enumerate() {
            for to in next {
                before[*to].push(from);
            }
        }
        let mut finished = Vec::with_capacity(self.next.len());
        let mut is_seen = vec![false; self.next.len()];
        for start in 0..self.next.len() {
            follow(&self.next, start, &mut is_seen, |point| {
                finished.push(point)
            });
        }
        let mut loops = vec![0; self.next.len()];
        is_seen.fill(false);
        for start in finished.into_iter().rev() {
            follow(&before, start, &mut is_seen, |point| loops[point] = start);
        }
        loops
    }
}

/// Calls `finish` with each point that `start` leads to and hasn't been seen, once all the points
/// that it leads to are finished.
fn follow(next: &[Vec<usize>], start: usize, is_seen: &mut [bool], mut finish: impl FnMut(usize)) {
    if std::mem::replace(&mut is_seen[start], true) {
        return;
    }
    let mut open = vec![(start, 0)];
    while let Some((point, index)) = open.last_mut() {
        match next[*point].get(*index) {
            Some(&following) => {
                *index += 1;
                if !std::mem::replace(&mut is_seen[following], true) {
                    open.push((following, 0));
                }
            }
            None => {
                finish(*point);
                open.pop();
            }
        }
    }
}
