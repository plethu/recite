//! What an Ink file is made of.
use std::borrow::Cow;

use crate::script::syntax::{Problem, SourceLine};

#[derive(Default)]
pub(super) struct File<'a> {
    /// What's outside any knot, which Ink plays first.
    pub(super) opening: Flow<'a>,
    pub(super) knots: Vec<Knot<'a>>,
    pub(super) functions: Vec<Function<'a>>,
    /// What can't be read.
    pub(super) broken: Vec<Problem<'a>>,
}

pub(super) struct Function<'a> {
    pub(super) name: &'a str,
    pub(super) at: SourceLine<'a>,
    pub(super) parameters: Vec<Parameter<'a>>,
    /// The `~` lines, when that's all it has.
    pub(super) logic: Option<Vec<&'a str>>,
}

#[derive(Clone, Copy)]
pub(super) struct Parameter<'a> {
    pub(super) name: &'a str,
    /// Whether the function can change the variable that it's given.
    pub(super) is_ref: bool,
}

pub(super) struct Knot<'a> {
    pub(super) name: &'a str,
    pub(super) at: SourceLine<'a>,
    pub(super) flow: Flow<'a>,
    pub(super) stitches: Vec<Stitch<'a>>,
}

pub(super) struct Stitch<'a> {
    pub(super) name: &'a str,
    pub(super) at: SourceLine<'a>,
    pub(super) flow: Flow<'a>,
}

/// The lines of a knot or stitch.
#[derive(Default)]
pub(super) struct Flow<'a> {
    pub(super) lines: Vec<SourceLine<'a>>,
    pub(super) items: Vec<Item<'a>>,
    /// What leaves no way to tell where the items start and end.
    pub(super) problems: Vec<Problem<'a>>,
}

impl Flow<'_> {
    /// Whether nothing plays here.
    pub(super) fn is_silent(&self) -> bool {
        self.problems.is_empty()
            && self
                .items
                .iter()
                .all(|item| matches!(item.kind, ItemKind::Comment(_) | ItemKind::Tags(_)))
    }
}

pub(super) struct Item<'a> {
    pub(super) at: SourceLine<'a>,
    pub(super) last: SourceLine<'a>,
    pub(super) kind: ItemKind<'a>,
}

pub(super) enum ItemKind<'a> {
    Comment(&'a str),
    /// A line with only tags, which belong to the next line of text.
    Tags(&'a str),
    Text(Content<'a>),
    /// What follows a `~`.
    Logic(&'a str),
    /// What follows a `VAR`.
    Variable(&'a str),
    /// What follows a `CONST`.
    /// What a `LIST` declares.
    List(&'a str),
    Constant(&'a str),
    External(&'a str),
    Include(&'a str),
    Choices(Vec<Choice<'a>>),
    /// The label of a gather.
    Label(&'a str),
    Branches(Vec<Branch<'a>>),
    /// Waits for the player when choices have been offered.
    Wait,
    Unsupported {
        detail: Cow<'static, str>,
        /// Whether the story never carries on after it.
        ends: bool,
    },
}

/// Text, and what follows it on its line.
#[derive(Clone, Copy, Default)]
pub(super) struct Content<'a> {
    pub(super) text: &'a str,
    /// From the first `#`.
    pub(super) tags: &'a str,
    pub(super) divert: Option<Divert<'a>>,
}

#[derive(Clone, Copy)]
pub(super) enum Divert<'a> {
    To(&'a str),
    End,
    Unsupported { detail: &'static str, ends: bool },
}

pub(super) struct Choice<'a> {
    /// Its place among all the choices of a story.
    pub(super) index: usize,
    pub(super) at: SourceLine<'a>,
    pub(super) last: SourceLine<'a>,
    pub(super) comments: Vec<&'a str>,
    pub(super) is_sticky: bool,
    pub(super) label: Option<&'a str>,
    pub(super) conditions: Vec<&'a str>,
    /// Shown in the choice, and said once it's chosen.
    pub(super) shared: Content<'a>,
    /// Shown only in the choice, in brackets.
    pub(super) offered: Option<Content<'a>>,
    /// Said only once it's chosen.
    pub(super) said: Content<'a>,
    pub(super) problem: Option<&'static str>,
    pub(super) body: Vec<Item<'a>>,
}

impl<'a> Choice<'a> {
    /// Whether it has no text, so it's what happens when no other choice is available.
    pub(super) const fn is_fallback(&self) -> bool {
        self.shared.text.is_empty()
            && self.shared.tags.is_empty()
            && self.offered.is_none()
            && self.problem.is_none()
    }

    pub(super) fn divert(&self) -> Option<Divert<'a>> {
        self.shared.divert.or(self.said.divert)
    }
}

pub(super) struct Branch<'a> {
    pub(super) at: SourceLine<'a>,
    pub(super) asks: Asks<'a>,
    pub(super) items: Vec<Item<'a>>,
}

#[derive(Clone, Copy)]
pub(super) enum Asks<'a> {
    Condition(&'a str),
    /// Whether `subject` is `value`.
    Case {
        subject: &'a str,
        value: &'a str,
    },
    /// The branch that plays when no other does.
    Nothing,
}

/// Calls `visitor` with each of `items`, and those inside them.
pub(super) fn visit<'i, 'a>(items: &'i [Item<'a>], visitor: &mut impl FnMut(&'i Item<'a>)) {
    for item in items {
        visitor(item);
        match &item.kind {
            ItemKind::Choices(choices) => {
                for choice in choices {
                    visit(&choice.body, visitor);
                }
            }
            ItemKind::Branches(branches) => {
                for branch in branches {
                    visit(&branch.items, visitor);
                }
            }
            _ => {}
        }
    }
}
