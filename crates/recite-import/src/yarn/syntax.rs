//! What a Yarn file is made of.
use std::borrow::Cow;

use super::Problem;

/// One line of a file, for reporting where something is.
#[derive(Clone, Copy, Debug)]
pub(super) struct SourceLine<'a> {
    pub(super) line_number: usize,
    pub(super) text: &'a str,
}

#[derive(Default)]
pub(super) struct Script<'a> {
    /// The comments before its first node.
    pub(super) comments: Vec<&'a str>,
    pub(super) nodes: Vec<Node<'a>>,
    /// What isn't a node.
    pub(super) broken: Vec<Problem<'a>>,
}

pub(super) struct Node<'a> {
    pub(super) title: &'a str,
    pub(super) at: SourceLine<'a>,
    pub(super) headers: Vec<Header<'a>>,
    /// The body as it's written.
    pub(super) lines: Vec<SourceLine<'a>>,
    pub(super) body: Vec<Statement<'a>>,
    /// What leaves no way to tell where the body's statements start and end.
    pub(super) problems: Vec<Problem<'a>>,
}

pub(super) struct Header<'a> {
    pub(super) key: &'a str,
    pub(super) value: &'a str,
    pub(super) at: SourceLine<'a>,
}

pub(super) struct Statement<'a> {
    pub(super) at: SourceLine<'a>,
    /// Its last line, such as the `<<endif>>` of an `<<if>>`.
    pub(super) last: SourceLine<'a>,
    pub(super) kind: StatementKind<'a>,
}

pub(super) enum StatementKind<'a> {
    Line(Said<'a>),
    Options(Vec<Choice<'a>>),
    If(Vec<Branch<'a>>),
    Jump(&'a str),
    Stop,
    Declare(&'a str),
    Set(&'a str),
    /// A command for the game.
    Command(&'a str),
    Comment(&'a str),
    /// Something Recite doesn't have.
    Unsupported {
        detail: Cow<'static, str>,
        /// Whether the dialogue never carries on after it.
        ends: bool,
    },
}

pub(super) struct Choice<'a> {
    pub(super) comments: Vec<&'a str>,
    pub(super) at: SourceLine<'a>,
    /// The last line of its body.
    pub(super) last: SourceLine<'a>,
    pub(super) said: Said<'a>,
    /// Why `said` can't be read.
    pub(super) problem: Option<String>,
    pub(super) body: Vec<Statement<'a>>,
}

pub(super) struct Branch<'a> {
    pub(super) at: SourceLine<'a>,
    /// `None` for `<<else>>`.
    pub(super) condition: Option<&'a str>,
    pub(super) body: Vec<Statement<'a>>,
}

/// What a line or option says, and what follows it.
#[derive(Default)]
pub(super) struct Said<'a> {
    pub(super) text: &'a str,
    pub(super) condition: Option<&'a str>,
    /// Without their `#`.
    pub(super) hashtags: Vec<&'a str>,
}

impl<'a> Said<'a> {
    pub(super) fn line_id(&self) -> Option<&'a str> {
        self.hashtags
            .iter()
            .find_map(|hashtag| hashtag.strip_prefix("line:"))
    }
}

impl Node<'_> {
    /// Whether this does nothing but declare variables.
    pub(super) fn only_declares(&self) -> bool {
        let is_declaration =
            |statement: &Statement<'_>| matches!(statement.kind, StatementKind::Declare(_));
        self.body.iter().any(is_declaration)
            && self
                .body
                .iter()
                .all(|statement| statement.is_comment() || is_declaration(statement))
    }
}

impl<'a> Statement<'a> {
    pub(super) const fn of_comment(at: SourceLine<'a>, comment: &'a str) -> Self {
        Self {
            at,
            last: at,
            kind: StatementKind::Comment(comment),
        }
    }

    /// Calls `visitor` with each statement, and those inside it.
    pub(super) fn visit(statements: &[Self], visitor: &mut impl FnMut(&Self)) {
        for statement in statements {
            visitor(statement);
            match &statement.kind {
                StatementKind::If(branches) => {
                    for branch in branches {
                        Self::visit(&branch.body, visitor);
                    }
                }
                StatementKind::Options(choices) => {
                    for choice in choices {
                        Self::visit(&choice.body, visitor);
                    }
                }
                _ => {}
            }
        }
    }

    pub(super) const fn comment(&self) -> Option<&'a str> {
        match self.kind {
            StatementKind::Comment(comment) => Some(comment),
            _ => None,
        }
    }
}

impl Choice<'_> {
    /// Whether the dialogue can carry on after this option.
    pub(super) fn completes(&self) -> bool {
        all_complete(&self.body)
    }
}

impl Statement<'_> {
    pub(super) const fn is_comment(&self) -> bool {
        matches!(self.kind, StatementKind::Comment(_))
    }

    /// Whether the dialogue can carry on after this.
    pub(super) fn completes(&self) -> bool {
        match &self.kind {
            StatementKind::Jump(_) | StatementKind::Stop => false,
            StatementKind::Unsupported { ends, .. } => !ends,
            // With no option to offer, Yarn Spinner carries on.
            StatementKind::Options(choices) => {
                choices.iter().all(|choice| choice.said.condition.is_some())
                    || choices.iter().any(Choice::completes)
            }
            StatementKind::If(branches) => {
                branches.iter().all(|branch| branch.condition.is_some())
                    || branches.iter().any(|branch| all_complete(&branch.body))
            }
            StatementKind::Line(_)
            | StatementKind::Declare(_)
            | StatementKind::Set(_)
            | StatementKind::Command(_)
            | StatementKind::Comment(_) => true,
        }
    }

    /// Whether an option in this carries on after it.
    pub(super) fn completes_in_option(&self) -> bool {
        match &self.kind {
            StatementKind::Options(_) => self.completes(),
            StatementKind::If(branches) => branches
                .iter()
                .any(|branch| branch.body.iter().any(Self::completes_in_option)),
            _ => false,
        }
    }
}

/// Whether the dialogue can carry on after all of `statements`.
fn all_complete(statements: &[Statement<'_>]) -> bool {
    statements.iter().all(Statement::completes)
}
