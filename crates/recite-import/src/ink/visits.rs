//! What a story asks about the parts that have already played, which Ink keeps count of.
//!
//! In Recite the game remembers, so each becomes a variable that changes where that part starts.
use std::collections::{BTreeMap, BTreeSet};

use super::content::{Braced, read_braces};
use super::expression::{is_function, parts};
use super::scan::{braced, find};
use super::story::{Scope, Story};
use super::syntax::{Asks, Choice, Content, Divert, File, Item, ItemKind, visit};
use crate::names::TakenNames;
use crate::script::expression::{Kind, Token};

#[derive(Default)]
pub(super) struct Visits {
    /// The variable for each part that anything asks about, by its path.
    variables: BTreeMap<String, String>,
    kinds: BTreeMap<String, Kind>,
    /// What starts at each title, from the outside in.
    starts: BTreeMap<String, Vec<Start>>,
}

/// A part that starts somewhere, and the variable that this changes.
pub(super) struct Start {
    path: String,
    pub(super) variable: String,
    pub(super) counts: bool,
    /// The title of what follows, for jumps from inside the part. Ink doesn't count those.
    pub(super) again: Option<String>,
}

/// What there is to know about a story's places.
#[derive(Default)]
struct Seen {
    /// The paths that expressions ask about, and whether any needs the count.
    asked: BTreeMap<String, bool>,
    /// Each jump, from the title it's in to the title it goes to.
    jumps: BTreeSet<(String, String)>,
    /// Each label, with the title it's in.
    labels: BTreeMap<String, String>,
    choice_labels: BTreeSet<String>,
}

fn is_inside(title: &str, path: &str) -> bool {
    title
        .strip_prefix(path)
        .is_some_and(|rest| rest.is_empty() || rest.starts_with('.'))
}

/// `title` and each part it's in, from the outside in.
fn paths(title: &str) -> impl Iterator<Item = &str> {
    let outer = title.match_indices('.').map(|(end, _)| &title[..end]);
    outer.chain([title])
}

impl Visits {
    pub(super) fn new(files: &[File<'_>], story: &Story<'_>, taken: &mut TakenNames) -> Self {
        let mut seen = Seen::default();
        for (scope, flow) in files.iter().flat_map(File::flows) {
            visit(&flow.items, &mut |item| seen.item(story, scope, item));
        }
        let mut visits = Self::default();
        // Ink also counts a part when a jump from elsewhere goes to somewhere inside it.
        let mut starts = BTreeSet::new();
        for (from, to) in &seen.jumps {
            let entered = paths(to).filter(|path| !is_inside(from, path));
            starts.extend(entered.map(|path| (to.as_str(), path)));
        }
        for (path, counts) in &seen.asked {
            starts.insert((story.place(Scope::default(), path).unwrap_or(path), path));
            let verb = match (seen.choice_labels.contains(path), counts) {
                (true, false) => "picked",
                (true, true) => "picks",
                (false, false) => "visited",
                (false, true) => "visits",
            };
            let variable = taken.claim_like(&format!("{verb}_{}", path.replace('.', "_")));
            let kind = if *counts { Kind::Count } else { Kind::Boolean };
            visits.kinds.insert(variable.clone(), kind);
            visits.variables.insert(path.clone(), variable);
        }
        for (title, path) in starts {
            let Some(variable) = visits.variables.get(path) else {
                continue;
            };
            visits
                .starts
                .entry(title.to_owned())
                .or_default()
                .push(Start {
                    path: path.to_owned(),
                    variable: variable.clone(),
                    counts: seen.asked.get(path).is_some_and(|counts| *counts),
                    again: None,
                });
        }
        let mut again = BTreeSet::new();
        let jumps = seen.jumps.iter().map(|(from, to)| (from, to));
        for (from, to) in jumps.chain(seen.labels.iter().map(|(label, from)| (from, label))) {
            if let Some(start) = visits.skipped(from, to)
                && start.again.is_none()
            {
                again.insert((to.clone(), start.path.clone()));
            }
        }
        let mut names = BTreeSet::new();
        for (title, path) in again {
            let mut name = format!("{title}.again");
            while names.contains(&name) || story.place(Scope::default(), &name).is_some() {
                name.push('_');
            }
            for start in visits.starts.get_mut(&title).into_iter().flatten() {
                if start.path == path {
                    start.again = Some(name.clone());
                }
            }
            names.insert(name);
        }
        visits
    }

    pub(super) fn kind(&self, variable: &str) -> Option<Kind> {
        self.kinds.get(variable).copied()
    }

    /// Whether `variable` is a number of times.
    pub(super) fn counts(&self, variable: &str) -> bool {
        self.kind(variable) == Some(Kind::Count)
    }

    /// The variable for the part at `path`.
    pub(super) fn variable(&self, path: &str) -> Option<&str> {
        self.variables.get(path).map(String::as_str)
    }

    /// What starts at `title`, from the outside in.
    pub(super) fn starting(&self, title: &str) -> &[Start] {
        self.starts.get(title).map_or(&[], Vec::as_slice)
    }

    /// The title that a jump from `from` to `to` goes to, past what it doesn't count.
    pub(super) fn target<'v>(&'v self, from: &str, to: &'v str) -> &'v str {
        let start = self.skipped(from, to);
        start.and_then(|start| start.again.as_deref()).unwrap_or(to)
    }

    /// The innermost part that starts at `to` and that a jump from `from` doesn't count.
    fn skipped(&self, from: &str, to: &str) -> Option<&Start> {
        let starts = self.starting(to).iter();
        starts
            .rev()
            .find(|start| start.counts && is_inside(from, &start.path))
    }
}

impl Seen {
    fn item(&mut self, story: &Story<'_>, scope: Scope<'_>, item: &Item<'_>) {
        match &item.kind {
            ItemKind::Text(content) => self.content(story, scope, content),
            ItemKind::Logic(source) => self.expression(story, scope, source, false),
            ItemKind::Label(label) => {
                self.labels.insert(scope.label(label), scope.title());
            }
            ItemKind::Choices(choices) => {
                for choice in choices {
                    self.choice(story, scope, choice);
                }
            }
            ItemKind::Branches(branches) => {
                for branch in branches {
                    match branch.asks {
                        Asks::Condition(source) => self.expression(story, scope, source, false),
                        Asks::Case { subject, .. } => {
                            self.expression(story, scope, subject, true);
                        }
                        Asks::Nothing => {}
                    }
                }
            }
            _ => {}
        }
    }

    fn choice(&mut self, story: &Story<'_>, scope: Scope<'_>, choice: &Choice<'_>) {
        if let Some(label) = choice.label {
            self.labels.insert(scope.label(label), scope.title());
            self.choice_labels.insert(scope.label(label));
        }
        for condition in &choice.conditions {
            self.expression(story, scope, condition, false);
        }
        let contents = [Some(choice.shared), choice.offered, Some(choice.said)];
        for content in contents.into_iter().flatten() {
            self.content(story, scope, &content);
        }
    }

    fn content(&mut self, story: &Story<'_>, scope: Scope<'_>, content: &Content<'_>) {
        self.text(story, scope, content.text);
        if let Some(Divert::To(target)) = content.divert
            && let Some(title) = story.place(scope, target)
        {
            self.jumps.insert((scope.title(), title.to_owned()));
        }
    }

    fn text(&mut self, story: &Story<'_>, scope: Scope<'_>, text: &str) {
        let mut rest = text;
        loop {
            rest = &rest[find(rest, |rest| rest.starts_with('{'))..];
            let Some((inner, after)) = braced(rest) else {
                return;
            };
            match read_braces(inner) {
                Braced::Value(source) => self.expression(story, scope, source, true),
                Braced::Either {
                    condition,
                    met,
                    otherwise,
                } => {
                    self.expression(story, scope, condition, false);
                    self.text(story, scope, met);
                    self.text(story, scope, otherwise.unwrap_or_default());
                }
                Braced::Sequence | Braced::Unreadable => {}
            }
            rest = after;
        }
    }

    /// `is_worth` is whether what matters is the value of all of `source`.
    fn expression(&mut self, story: &Story<'_>, scope: Scope<'_>, source: &str, is_worth: bool) {
        let tokens = parts(source).unwrap_or_default();
        for (index, token) in tokens.iter().enumerate() {
            let Token::Name(name) = token else {
                continue;
            };
            if is_function(&tokens, index) || story.is_variable(name) {
                continue;
            }
            let Some((path, _)) = story.path(scope, name) else {
                continue;
            };
            let before = index.checked_sub(1).and_then(|before| tokens.get(before));
            let is_counted = [before, tokens.get(index + 1)]
                .into_iter()
                .flatten()
                .any(needs_count);
            let counts = self.asked.entry(path.to_owned()).or_default();
            *counts |= is_counted || is_worth && tokens.len() == 1;
        }
    }
}

/// Whether what's beside `token` has to be a number.
fn needs_count(token: &Token<'_>) -> bool {
    matches!(
        token,
        Token::Name("mod")
            | Token::Symbol("==" | "!=" | "<" | ">" | "<=" | ">=" | "+" | "-" | "*" | "/" | "%")
    )
}
