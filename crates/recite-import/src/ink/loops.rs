//! Which choices a story can come back to, where it matters that Ink only offers a `*` once.
use std::collections::{BTreeMap, BTreeSet};

use super::story::{Scope, Story};
use super::syntax::{Content, Divert, File, Flow, Item, ItemKind};
use crate::script::syntax::SourceLine;

/// The knot or stitch whose items are being followed.
#[derive(Clone, Copy)]
struct Here<'s, 'f, 'a> {
    story: &'s Story<'a>,
    scope: Scope<'a>,
    flow: &'f Flow<'a>,
}

/// The ways through a story, between numbered points.
struct Paths<'s> {
    next: Vec<Vec<usize>>,
    places: BTreeMap<&'s str, usize>,
    /// The index of each choice, with where it's offered and where it leads.
    choices: Vec<(usize, usize, usize)>,
    /// Where a `->->` goes, to the end of every tunnel.
    returns: usize,
}

/// The index of each choice that can be offered again once it's chosen.
pub(super) fn repeated(files: &[File<'_>], story: &Story<'_>) -> BTreeSet<usize> {
    let mut paths = Paths {
        next: vec![Vec::new()],
        places: BTreeMap::new(),
        choices: Vec::new(),
        returns: 0,
    };
    for (scope, flow) in files.iter().flat_map(File::flows) {
        let start = match story.place(Scope::default(), &scope.title()) {
            Some(title) => paths.place(title),
            None => paths.point(),
        };
        paths.items(Here { story, scope, flow }, &flow.items, start);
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
    fn items<'a>(&mut self, here: Here<'s, '_, 'a>, items: &[Item<'a>], mut at: usize) -> usize {
        let Here { story, scope, .. } = here;
        for item in items {
            match &item.kind {
                ItemKind::Text(content) => at = self.divert(here, content, item.at, at),
                ItemKind::Unsupported { ends, .. } => {
                    at = self.by_hand(here, (item.at, item.last), at, *ends);
                }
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
                            end = self.divert(here, content, choice.at, end);
                        }
                        let end = self.items(here, &choice.body, end);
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
                        let end = self.items(here, &branch.items, start);
                        self.next[end].push(after);
                    }
                    at = after;
                }
                _ => {}
            }
        }
        at
    }

    /// Follows `content`, which is on `line`, and returns where it ends.
    fn divert<'a>(
        &mut self,
        here: Here<'s, '_, 'a>,
        content: &Content<'a>,
        line: SourceLine<'a>,
        at: usize,
    ) -> usize {
        if content.is_left_with_jumps() {
            let ends = matches!(
                content.divert,
                Some(Divert::To(_) | Divert::End | Divert::Unsupported { ends: true, .. })
            );
            return self.by_hand(here, (line, line), at, ends);
        }
        let target = match content.divert {
            None => return at,
            Some(Divert::To(target)) => here.story.place(here.scope, target),
            Some(Divert::End | Divert::Unsupported { .. }) => None,
        };
        if let Some(title) = target {
            let target = self.place(title);
            self.next[at].push(target);
        }
        self.point()
    }

    /// Follows the jumps on the lines from `first` to `last`, which are left to convert by hand.
    fn by_hand<'a>(
        &mut self,
        here: Here<'s, '_, 'a>,
        (first, last): (SourceLine<'a>, SourceLine<'a>),
        at: usize,
        ends: bool,
    ) -> usize {
        for path in here.flow.arrows(first, last) {
            if let Some(title) = here.story.place(here.scope, path) {
                let target = self.place(title);
                self.next[at].push(target);
            }
        }
        let after = self.point();
        if ends {
            self.next[at].push(self.returns);
        } else {
            self.next[at].push(after);
            self.next[self.returns].push(after);
        }
        after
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
