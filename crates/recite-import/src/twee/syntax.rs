//! What a passage is made of, whichever story format it's for.
use std::borrow::Cow;

use crate::script::syntax::{Effect, SourceLine};

pub(super) struct Item<'a> {
    pub(super) at: SourceLine<'a>,
    pub(super) last: SourceLine<'a>,
    pub(super) kind: ItemKind<'a>,
}

pub(super) enum ItemKind<'a> {
    Text(String),
    /// Where a line of the passage ends.
    Break,
    /// A line break that's part of the text.
    LineBreak,
    /// Where text such as bold starts or stops.
    Style {
        name: &'static str,
        opens: bool,
    },
    /// Shows what an expression is worth.
    Show(&'a str),
    Link(Link<'a>),
    If(Vec<Branch<'a>>),
    /// Changes a variable, or calls a function.
    Logic(&'a str),
    Effect(Effect<'a>),
    GoTo(Cow<'a, str>),
    Stop,
    Comment(&'a str),
    /// Something Recite doesn't have.
    Unsupported(crate::guidance::Advice),
}

pub(super) struct Link<'a> {
    /// The label as it's written.
    pub(super) source: &'a str,
    pub(super) label: Vec<Item<'a>>,
    pub(super) target: Cow<'a, str>,
    /// What happens when it's picked, before the target plays.
    pub(super) actions: Vec<Item<'a>>,
    /// What Recite needed for the choice, before it was exported.
    pub(super) needs: Option<Asks<'a>>,
}

pub(super) struct Branch<'a> {
    pub(super) at: SourceLine<'a>,
    pub(super) asks: Asks<'a>,
    pub(super) items: Vec<Item<'a>>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Asks<'a> {
    Condition(&'a str),
    Not(&'a str),
    /// Whether `subject` is any of `values`.
    Case {
        subject: &'a str,
        values: &'a str,
    },
    /// A condition as an export writes it.
    Exported(&'a str),
    /// The branch that plays when no other does.
    Nothing,
}

impl Item<'_> {
    /// Whether this is part of what one line of text says.
    pub(super) fn is_inline(&self) -> bool {
        match &self.kind {
            ItemKind::Text(_)
            | ItemKind::LineBreak
            | ItemKind::Style { .. }
            | ItemKind::Show(_)
            | ItemKind::Link(_)
            | ItemKind::Comment(_) => true,
            ItemKind::If(branches) => branches
                .iter()
                .all(|branch| branch.items.iter().all(Self::is_inline)),
            _ => false,
        }
    }

    pub(super) fn is_blank(&self) -> bool {
        match &self.kind {
            ItemKind::Text(text) => text.trim().is_empty(),
            ItemKind::Break | ItemKind::LineBreak | ItemKind::Style { .. } => true,
            _ => false,
        }
    }

    /// Whether the player can pick a link in this.
    pub(super) fn offers(&self) -> bool {
        match &self.kind {
            ItemKind::Link(_) => true,
            ItemKind::If(branches) => branches
                .iter()
                .any(|branch| branch.items.iter().any(Self::offers)),
            _ => false,
        }
    }
}

/// Calls `visitor` with each of `items`, and those inside them.
pub(super) fn visit<'i, 'a>(items: &'i [Item<'a>], visitor: &mut impl FnMut(&'i Item<'a>)) {
    for item in items {
        visitor(item);
        match &item.kind {
            ItemKind::Link(link) => {
                visit(&link.label, visitor);
                visit(&link.actions, visitor);
            }
            ItemKind::If(branches) => {
                for branch in branches {
                    visit(&branch.items, visitor);
                }
            }
            _ => {}
        }
    }
}
