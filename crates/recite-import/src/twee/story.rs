//! What there is to know about a story, across all its files.
use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};

use super::expression::assigned;
use super::format::Format;
use super::syntax::{Asks, Item, ItemKind, visit};
use super::visits::Visits;
use crate::names::TakenNames;
use crate::script::expression::{Assignment, Kind};

pub(super) struct Story<'a> {
    pub(super) format: Format,
    titles: BTreeSet<Cow<'a, str>>,
    /// The passages with nothing in them that an export adds for the end of the dialogue.
    ends: BTreeSet<Cow<'a, str>>,
    kinds: BTreeMap<String, Kind>,
    pub(super) visits: Visits,
}

/// What an export calls the passage for the end of the dialogue.
const END: &str = "END";

impl<'a> Story<'a> {
    /// `passages` are the title of each, what's in it, and whether links can go to it.
    pub(super) fn new<'i>(
        format: Format,
        start: Option<&str>,
        passages: impl Iterator<Item = (&'i Cow<'a, str>, &'i [Item<'a>], bool)> + Clone,
    ) -> Self
    where
        'a: 'i,
    {
        let mut story = Self {
            format,
            titles: passages
                .clone()
                .filter(|(.., is_dialogue)| *is_dialogue)
                .map(|(title, ..)| title.clone())
                .collect(),
            ends: BTreeSet::new(),
            kinds: BTreeMap::new(),
            visits: Visits::default(),
        };
        for (title, items, _) in passages {
            // An export has a passage with nothing in it for each block with nothing in it too.
            let is_end = title == END || format == Format::Recite;
            if is_end && start != Some(title.as_ref()) && items.iter().all(Item::is_blank) {
                story.ends.insert(title.clone());
            }
            visit(items, &mut |item| story.note(title, item));
        }
        let mut taken = TakenNames::default();
        for variable in story.kinds.keys() {
            taken.claim(variable);
        }
        story.visits.name(&mut taken);
        story
    }

    fn note(&mut self, title: &str, item: &Item<'_>) {
        match &item.kind {
            ItemKind::Logic(source) => {
                self.visits.note(title, source, false);
                if let Some((variable, assignment)) = assigned(source) {
                    let kind = match assignment {
                        Assignment::Set(value) => Kind::of(&value),
                        Assignment::Change(_) => Kind::Number,
                    };
                    self.kinds.entry(variable.into_owned()).or_insert(kind);
                }
            }
            ItemKind::Show(source) => self.visits.note(title, source, true),
            ItemKind::If(branches) => {
                for branch in branches {
                    match branch.asks {
                        Asks::Condition(source) | Asks::Not(source) => {
                            self.visits.note(title, source, false);
                        }
                        Asks::Case { subject, .. } => self.visits.note(title, subject, true),
                        Asks::Exported(_) | Asks::Nothing => {}
                    }
                }
            }
            _ => {}
        }
    }

    pub(super) fn has(&self, title: &str) -> bool {
        self.titles.contains(title)
    }

    pub(super) fn is_end(&self, title: &str) -> bool {
        self.ends.contains(title)
    }

    pub(super) fn kind(&self, variable: &str) -> Option<Kind> {
        let kind = self.kinds.get(variable).copied();
        kind.or_else(|| self.visits.kind(variable))
    }
}
