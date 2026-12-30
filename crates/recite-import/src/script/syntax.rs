//! What a script is made of, whichever tool it's from.
use std::borrow::Cow;

use super::expression::{Assignment, Expression, Literal};
use super::text::Text;
use crate::{MigrationRemedy, guidance::Advice};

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
#[derive(Clone, Debug)]
pub(crate) struct Problem<'a> {
    pub(crate) at: SourceLine<'a>,
    pub(crate) advice: Advice,
    pub(crate) choice_remedy: Option<MigrationRemedy>,
}

impl<'a> Problem<'a> {
    pub(crate) fn new(at: SourceLine<'a>, detail: impl Into<Advice>) -> Self {
        Self {
            at,
            advice: detail.into(),
            choice_remedy: None,
        }
    }
}

#[derive(Default)]
pub(crate) struct Script<'a> {
    /// The comments before its first node.
    pub(crate) comments: Vec<&'a str>,
    pub(crate) nodes: Vec<Node<'a>>,
    /// The node the project starts at, for the one script that says.
    pub(crate) start: Option<Cow<'a, str>>,
    /// What isn't a node.
    pub(crate) broken: Vec<Problem<'a>>,
    /// What's left out.
    pub(crate) losses: Vec<Problem<'a>>,
}

pub(crate) struct Node<'a> {
    pub(crate) title: Cow<'a, str>,
    pub(crate) at: SourceLine<'a>,
    pub(crate) headers: Vec<Header<'a>>,
    /// What has to be true for Yarn Spinner to choose it.
    pub(crate) conditions: Vec<Header<'a>>,
    /// The body as it's written.
    pub(crate) lines: Vec<SourceLine<'a>>,
    pub(crate) body: Vec<Statement<'a>>,
    /// What leaves no way to tell where the body's statements start and end.
    pub(crate) problems: Vec<Problem<'a>>,
}

pub(crate) struct Header<'a> {
    pub(crate) key: Cow<'a, str>,
    pub(crate) value: Cow<'a, str>,
    pub(crate) at: SourceLine<'a>,
}

pub(crate) struct Statement<'a> {
    /// Its first line if it's left to convert, such as one with tags for it.
    pub(crate) from: SourceLine<'a>,
    pub(crate) at: SourceLine<'a>,
    /// Its last line, such as the `<<endif>>` of a Yarn `<<if>>`.
    pub(crate) last: SourceLine<'a>,
    pub(crate) kind: StatementKind<'a>,
}

/// What can't be read says why.
pub(crate) enum StatementKind<'a> {
    Line(Box<Said<'a>>),
    Options(Options<'a>),
    If(Vec<Branch<'a>>),
    Jump(Cow<'a, str>),
    /// Starts a part of the node that others can jump to by this title.
    Label(Cow<'a, str>),
    Stop,
    /// A variable and its first value.
    Declare(Result<(Cow<'a, str>, Literal<'a>), String>),
    Set(Result<(Cow<'a, str>, Assignment<'a>), Advice>),
    Effect(Effect<'a>),
    Comment(&'a str),
    /// Something Recite doesn't have.
    Unsupported {
        detail: Advice,
        /// Whether the dialogue never carries on after it.
        ends: bool,
    },
}

/// Options that are offered together.
pub(crate) struct Options<'a> {
    pub(crate) choices: Vec<Choice<'a>>,
    /// Whether the dialogue carries on when none is available.
    pub(crate) can_be_passed: bool,
}

/// Something the game does.
#[derive(Clone)]
pub(crate) struct Effect<'a> {
    pub(crate) function: Cow<'a, str>,
    pub(crate) args: Result<Args<'a>, Advice>,
}

#[derive(Clone)]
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

#[derive(Clone)]
pub(crate) struct Word {
    pub(crate) text: String,
    pub(crate) is_quoted: bool,
}

pub(crate) struct Choice<'a> {
    pub(crate) comments: Vec<&'a str>,
    pub(crate) at: SourceLine<'a>,
    /// The last line of its body.
    pub(crate) last: SourceLine<'a>,
    pub(crate) said: Result<Said<'a>, Advice>,
    /// Whether its text is said once it's chosen.
    pub(crate) echoes: bool,
    pub(crate) body: Vec<Statement<'a>>,
}

pub(crate) struct Branch<'a> {
    pub(crate) at: SourceLine<'a>,
    /// `None` for the one that plays when no other does.
    pub(crate) condition: Option<Result<Expression<'a>, Advice>>,
    pub(crate) body: Vec<Statement<'a>>,
}

/// What a line or option says, and what goes with it.
pub(crate) struct Said<'a> {
    pub(crate) text: Result<Text, Advice>,
    pub(crate) condition: Option<Result<Expression<'a>, Advice>>,
    pub(crate) id: Option<Cow<'a, str>>,
    pub(crate) hashtags: Vec<Hashtag<'a>>,
}

#[derive(Clone, Eq, PartialEq)]
pub(crate) struct Hashtag<'a> {
    pub(crate) key: Cow<'a, str>,
    pub(crate) value: Cow<'a, str>,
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
    /// A statement that's all on one line.
    pub(crate) const fn on(at: SourceLine<'a>, kind: StatementKind<'a>) -> Self {
        Self {
            from: at,
            at,
            last: at,
            kind,
        }
    }

    pub(crate) const fn of_comment(at: SourceLine<'a>, comment: &'a str) -> Self {
        Self::on(at, StatementKind::Comment(comment))
    }

    /// Calls `visitor` with each statement, and those inside it.
    pub(crate) fn visit(statements: &[Self], visitor: &mut impl FnMut(&Self)) {
        for statement in statements {
            visitor(statement);
            for body in statement.bodies() {
                Self::visit(body, visitor);
            }
        }
    }

    /// The statements in each of its branches or options.
    pub(crate) fn bodies(&self) -> impl Iterator<Item = &[Self]> {
        let (branches, choices) = match &self.kind {
            StatementKind::If(branches) => (branches.as_slice(), &[][..]),
            StatementKind::Options(options) => (&[][..], options.choices.as_slice()),
            _ => (&[][..], &[][..]),
        };
        let branches = branches.iter().map(|branch| branch.body.as_slice());
        branches.chain(choices.iter().map(|choice| choice.body.as_slice()))
    }

    pub(crate) const fn comment(&self) -> Option<&'a str> {
        match self.kind {
            StatementKind::Comment(comment) => Some(comment),
            _ => None,
        }
    }
}

impl Options<'_> {
    /// Whether there can be no option available.
    fn can_run_out(&self) -> bool {
        self.choices.iter().all(Choice::is_conditional)
    }
}

impl Choice<'_> {
    /// Whether the dialogue can carry on after this option.
    pub(crate) fn completes(&self) -> bool {
        Ending::of(&self.body).is_reached()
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
        self.ending().is_reached()
    }

    fn ending(&self) -> Ending {
        let is_passed = match &self.kind {
            StatementKind::Label(_) => {
                return Ending {
                    from_start: true,
                    from_label: true,
                };
            }
            StatementKind::Jump(_) | StatementKind::Stop => false,
            StatementKind::Unsupported { ends, .. } => !ends,
            StatementKind::Options(options) => options.can_run_out() && options.can_be_passed,
            StatementKind::If(branches) => branches.iter().all(|branch| branch.condition.is_some()),
            StatementKind::Line(_)
            | StatementKind::Declare(_)
            | StatementKind::Set(_)
            | StatementKind::Effect(_)
            | StatementKind::Comment(_) => true,
        };
        let mut ending = Ending {
            from_start: is_passed,
            from_label: false,
        };
        for body in self.bodies().map(Ending::of) {
            ending.from_start |= body.from_start;
            ending.from_label |= body.from_label;
        }
        ending
    }

    /// Whether anything inside this is a label.
    pub(crate) fn has_label(&self) -> bool {
        let mut has_label = false;
        for body in self.bodies() {
            Self::visit(body, &mut |statement| {
                has_label |= matches!(statement.kind, StatementKind::Label(_));
            });
        }
        has_label
    }

    /// Whether an option in this carries on after it, or what follows a label does.
    pub(crate) fn completes_in_option(&self) -> bool {
        match &self.kind {
            StatementKind::Label(_) => true,
            StatementKind::Options(_) => self.completes(),
            StatementKind::If(branches) => branches
                .iter()
                .any(|branch| branch.body.iter().any(Self::completes_in_option)),
            _ => false,
        }
    }
}

/// What can reach the end of some statements.
#[derive(Clone, Copy)]
struct Ending {
    from_start: bool,
    /// Whatever comes before a label, others can jump to it.
    from_label: bool,
}

impl Ending {
    fn of(statements: &[Statement<'_>]) -> Self {
        let mut ending = Self {
            from_start: true,
            from_label: false,
        };
        for statement in statements.iter().rev().map(Statement::ending) {
            ending.from_label |= statement.from_label;
            ending.from_start = statement.from_start;
            if !ending.from_start {
                break;
            }
        }
        ending
    }

    const fn is_reached(self) -> bool {
        self.from_start || self.from_label
    }
}
