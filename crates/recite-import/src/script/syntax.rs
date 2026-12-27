//! What a script is made of, whichever tool it's from.
use std::borrow::Cow;

use super::expression::{Assignment, Expression, Literal};
use super::text::Text;

/// How deep options, branches and conditions can go. Recite's own parser follows them with the
/// stack.
pub(crate) const MAX_NESTING: usize = 64;

/// One line of a file, for reporting where something is.
#[derive(Clone, Copy, Debug)]
pub(crate) struct SourceLine<'a> {
    pub(crate) line_number: usize,
    pub(crate) text: &'a str,
}

/// Something to report about a line.
#[derive(Debug)]
pub(crate) struct Problem<'a> {
    pub(crate) at: SourceLine<'a>,
    pub(crate) detail: Cow<'static, str>,
}

impl<'a> Problem<'a> {
    pub(crate) fn new(at: SourceLine<'a>, detail: impl Into<Cow<'static, str>>) -> Self {
        Self {
            at,
            detail: detail.into(),
        }
    }
}

#[derive(Default)]
pub(crate) struct Script<'a> {
    /// The comments before its first node.
    pub(crate) comments: Vec<&'a str>,
    pub(crate) nodes: Vec<Node<'a>>,
    /// What isn't a node.
    pub(crate) broken: Vec<Problem<'a>>,
}

pub(crate) struct Node<'a> {
    pub(crate) title: &'a str,
    pub(crate) at: SourceLine<'a>,
    pub(crate) headers: Vec<Header<'a>>,
    /// The body as it's written.
    pub(crate) lines: Vec<SourceLine<'a>>,
    pub(crate) body: Vec<Statement<'a>>,
    /// What leaves no way to tell where the body's statements start and end.
    pub(crate) problems: Vec<Problem<'a>>,
}

pub(crate) struct Header<'a> {
    pub(crate) key: &'a str,
    pub(crate) value: &'a str,
    pub(crate) at: SourceLine<'a>,
}

pub(crate) struct Statement<'a> {
    pub(crate) at: SourceLine<'a>,
    /// Its last line, such as the `<<endif>>` of a Yarn `<<if>>`.
    pub(crate) last: SourceLine<'a>,
    pub(crate) kind: StatementKind<'a>,
}

/// What can't be read says why.
pub(crate) enum StatementKind<'a> {
    Line(Said<'a>),
    Options(Vec<Choice<'a>>),
    If(Vec<Branch<'a>>),
    Jump(&'a str),
    Stop,
    /// A variable and its first value.
    Declare(Result<(&'a str, Literal<'a>), String>),
    Set(Result<(&'a str, Assignment<'a>), String>),
    Effect(Effect<'a>),
    Comment(&'a str),
    /// Something Recite doesn't have.
    Unsupported {
        detail: Cow<'static, str>,
        /// Whether the dialogue never carries on after it.
        ends: bool,
    },
}

/// Something the game does.
pub(crate) struct Effect<'a> {
    pub(crate) function: Cow<'a, str>,
    pub(crate) args: Result<Args<'a>, String>,
}

pub(crate) enum Args<'a> {
    Values(Vec<Literal<'a>>),
    /// Only a schema can give these types.
    Words(Vec<Word>),
}

impl Args<'_> {
    pub(crate) const fn len(&self) -> usize {
        match self {
            Self::Values(values) => values.len(),
            Self::Words(words) => words.len(),
        }
    }
}

pub(crate) struct Word {
    pub(crate) text: String,
    pub(crate) is_quoted: bool,
}

pub(crate) struct Choice<'a> {
    pub(crate) comments: Vec<&'a str>,
    pub(crate) at: SourceLine<'a>,
    /// The last line of its body.
    pub(crate) last: SourceLine<'a>,
    pub(crate) said: Result<Said<'a>, String>,
    pub(crate) body: Vec<Statement<'a>>,
}

pub(crate) struct Branch<'a> {
    pub(crate) at: SourceLine<'a>,
    /// `None` for the one that plays when no other does.
    pub(crate) condition: Option<Result<Expression<'a>, String>>,
    pub(crate) body: Vec<Statement<'a>>,
}

/// What a line or option says, and what goes with it.
pub(crate) struct Said<'a> {
    pub(crate) text: Result<Text, String>,
    pub(crate) condition: Option<Result<Expression<'a>, String>>,
    pub(crate) id: Option<&'a str>,
    pub(crate) hashtags: Vec<Hashtag<'a>>,
}

pub(crate) struct Hashtag<'a> {
    pub(crate) key: &'a str,
    pub(crate) value: &'a str,
    /// Without its `#`.
    pub(crate) written: &'a str,
}

impl Node<'_> {
    /// Whether this does nothing but declare variables.
    pub(crate) fn only_declares(&self) -> bool {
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
    pub(crate) const fn of_comment(at: SourceLine<'a>, comment: &'a str) -> Self {
        Self {
            at,
            last: at,
            kind: StatementKind::Comment(comment),
        }
    }

    /// Calls `visitor` with each statement, and those inside it.
    pub(crate) fn visit(statements: &[Self], visitor: &mut impl FnMut(&Self)) {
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

    pub(crate) const fn comment(&self) -> Option<&'a str> {
        match self.kind {
            StatementKind::Comment(comment) => Some(comment),
            _ => None,
        }
    }
}

impl Choice<'_> {
    /// Whether the dialogue can carry on after this option.
    pub(crate) fn completes(&self) -> bool {
        all_complete(&self.body)
    }

    fn is_conditional(&self) -> bool {
        let said = self.said.as_ref();
        said.is_ok_and(|said| said.condition.is_some())
    }
}

impl Statement<'_> {
    pub(crate) const fn is_comment(&self) -> bool {
        matches!(self.kind, StatementKind::Comment(_))
    }

    /// Whether the dialogue can carry on after this.
    pub(crate) fn completes(&self) -> bool {
        match &self.kind {
            StatementKind::Jump(_) | StatementKind::Stop => false,
            StatementKind::Unsupported { ends, .. } => !ends,
            // With no option to offer, the dialogue carries on.
            StatementKind::Options(choices) => {
                choices.iter().all(Choice::is_conditional) || choices.iter().any(Choice::completes)
            }
            StatementKind::If(branches) => {
                branches.iter().all(|branch| branch.condition.is_some())
                    || branches.iter().any(|branch| all_complete(&branch.body))
            }
            StatementKind::Line(_)
            | StatementKind::Declare(_)
            | StatementKind::Set(_)
            | StatementKind::Effect(_)
            | StatementKind::Comment(_) => true,
        }
    }

    /// Whether an option in this carries on after it.
    pub(crate) fn completes_in_option(&self) -> bool {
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
