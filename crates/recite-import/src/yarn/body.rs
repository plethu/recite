//! The body of a node as statements.
use crate::{MigrationRemedy, guidance::Advice};
use std::iter::Peekable;
use std::vec::IntoIter;

use super::content::{Command, Content, Enclosing, content};
use super::layout::{Layout, layout};
use super::{MAX_NESTING, Problem, expression};
use crate::script::syntax::{Branch, Choice, Options, Said, SourceLine, Statement, StatementKind};
use crate::script::text::Tags;

struct BodyLine<'a> {
    at: SourceLine<'a>,
    content: Content<'a>,
    /// What follows it after `//`.
    comment: Option<&'a str>,
}

enum Token<'a> {
    Line(Box<BodyLine<'a>>),
    Indent,
    Dedent,
    GroupEnd,
}

pub(super) struct Reader<'a> {
    tokens: Peekable<IntoIter<Token<'a>>>,
    /// The last line taken from `tokens`.
    last: Option<SourceLine<'a>>,
    open_levels: usize,
    /// Whether the rest of the node was skipped.
    gave_up: bool,
    problems: Vec<Problem<'a>>,
}

impl<'a> Reader<'a> {
    /// Reads a node's body, to follow `statements`.
    pub(super) fn read(
        body: &[SourceLine<'a>],
        mut statements: Vec<Statement<'a>>,
        tags: &Tags<'_>,
    ) -> (Vec<Statement<'a>>, Vec<Problem<'a>>) {
        let tokens = layout(body).into_iter().map(|part| match part {
            Layout::Indent => Token::Indent,
            Layout::Dedent => Token::Dedent,
            Layout::GroupEnd => Token::GroupEnd,
            Layout::Line(at) => {
                let (content, comment) = content(at.text, tags);
                Token::Line(Box::new(BodyLine {
                    at,
                    content,
                    comment,
                }))
            }
        });
        let mut reader = Self {
            tokens: tokens.collect::<Vec<_>>().into_iter().peekable(),
            last: None,
            open_levels: 0,
            gave_up: false,
            problems: Vec::new(),
        };
        reader.statements(&mut statements);
        while let Some(token) = reader.tokens.next() {
            if let Token::Line(line) = token {
                let opener = match line.content {
                    Content::Command(Command::Close(enclosing)) => enclosing.name(),
                    _ => "if",
                };
                let detail = format!("No `<<{opener}>>` is open here.");
                reader.problems.push(Problem::new(line.at, detail));
            }
            reader.statements(&mut statements);
        }
        (statements, reader.problems)
    }

    fn next_if(&mut self, is_wanted: impl FnOnce(&Token<'a>) -> bool) -> Option<Token<'a>> {
        let token = self.tokens.next_if(is_wanted)?;
        if let Token::Line(line) = &token {
            self.last = Some(line.at);
        }
        Some(token)
    }

    /// Takes the next line if it's wanted.
    fn next_is(&mut self, is_wanted: impl Fn(&Content<'a>) -> bool) -> bool {
        self.next_if(|token| matches!(token, Token::Line(line) if is_wanted(&line.content)))
            .is_some()
    }

    /// Reads statements up to the end of an option's body, or a command that closes another.
    fn statements(&mut self, statements: &mut Vec<Statement<'a>>) {
        let mut in_group = false;
        loop {
            let token = self.next_if(|token| match token {
                Token::Dedent => false,
                Token::Line(line) => !matches!(
                    line.content,
                    Content::Command(
                        Command::ElseIf(_) | Command::Else | Command::EndIf | Command::Close(_)
                    )
                ),
                Token::Indent | Token::GroupEnd => true,
            });
            let line = match token {
                None => return,
                Some(Token::Line(line)) => line,
                Some(Token::Indent) => {
                    self.statements(statements);
                    self.next_if(|token| matches!(token, Token::Dedent));
                    continue;
                }
                Some(Token::Dedent | Token::GroupEnd) => {
                    in_group = false;
                    continue;
                }
            };
            let at = line.at;
            if matches!(
                line.content,
                Content::Option(_)
                    | Content::GroupedLine
                    | Content::Command(Command::If(_) | Command::Open(_))
            ) && self.open_levels == MAX_NESTING
            {
                self.give_up(at);
                return;
            }
            if let Content::Broken(problem) = line.content {
                self.problems.push(Problem::new(at, problem));
                continue;
            }
            if let Content::Option(said) = line.content {
                self.option(at, said, line.comment, in_group, statements);
                in_group = true;
                continue;
            }
            statements.extend(
                line.comment
                    .map(|comment| Statement::of_comment(at, comment)),
            );
            let kind = match line.content {
                Content::Comment(comment) => StatementKind::Comment(comment),
                Content::Line(said) => StatementKind::Line(said.into()),
                Content::Command(Command::Statement(kind)) => *kind,
                Content::Command(Command::If(condition)) => {
                    let (branches, comment) = self.branches(at, condition);
                    statements.push(Statement {
                        from: at,
                        at,
                        last: self.last.unwrap_or(at),
                        kind: StatementKind::If(branches),
                    });
                    statements.extend(comment);
                    continue;
                }
                Content::Command(Command::Open(enclosing)) => self.enclosed(at, enclosing),
                Content::GroupedLine => {
                    self.body();
                    while self.next_is(|content| matches!(content, Content::GroupedLine)) {
                        self.body();
                    }
                    StatementKind::Unsupported {
                        detail: Advice::with(
                            "Recite has no line groups. Use a condition to choose between lines.",
                            MigrationRemedy::LineGroup,
                        ),
                        ends: false,
                    }
                }
                Content::Broken(_) | Content::Option(_) | Content::Command(_) => continue,
            };
            statements.push(Statement {
                from: at,
                at,
                last: self.last.unwrap_or(at),
                kind,
            });
        }
    }

    /// Reads what `enclosing` goes around, which has nowhere to go in Recite.
    fn enclosed(&mut self, at: SourceLine<'a>, enclosing: Enclosing) -> StatementKind<'a> {
        let name = enclosing.name();
        self.open_levels += 1;
        loop {
            self.statements(&mut Vec::new());
            if self.next_is(|content| {
                matches!(content, Content::Command(Command::Close(closed)) if *closed == enclosing)
            }) {
                break;
            }
            if enclosing == Enclosing::Once
                && self.next_is(|content| matches!(content, Content::Command(Command::Else)))
            {
                continue;
            }
            if !self.gave_up {
                let detail = format!("This `<<{name}>>` has no `<<end{name}>>`.");
                self.problems.push(Problem::new(at, detail));
            }
            break;
        }
        self.open_levels -= 1;
        StatementKind::Unsupported {
            detail: enclosing.instead(),
            ends: false,
        }
    }

    /// Reads the body of an option or a grouped line, if it has one.
    fn body(&mut self) -> Vec<Statement<'a>> {
        let mut body = Vec::new();
        let starts_body = self.next_if(|token| matches!(token, Token::Indent));
        if starts_body.is_some() {
            self.open_levels += 1;
            self.statements(&mut body);
            self.open_levels -= 1;
            self.next_if(|token| matches!(token, Token::Dedent));
        }
        body
    }

    fn give_up(&mut self, at: SourceLine<'a>) {
        self.gave_up = true;
        self.tokens = Vec::new().into_iter().peekable();
        self.problems.push(Problem::new(
            at,
            format!(
                "This is nested more than {MAX_NESTING} levels deep. Move some of it to \
                 another node."
            ),
        ));
    }

    /// Reads an option's body, and adds the option to the group it's in.
    fn option(
        &mut self,
        at: SourceLine<'a>,
        said: Result<Said<'a>, String>,
        comment: Option<&'a str>,
        in_group: bool,
        statements: &mut Vec<Statement<'a>>,
    ) {
        let body = self.body();
        let last = self.last.unwrap_or(at);
        let group = statements
            .iter()
            .rposition(|statement| !statement.is_comment())
            .filter(|index| {
                in_group && matches!(statements[*index].kind, StatementKind::Options(_))
            });
        let mut comments = group.map_or_else(Vec::new, |index| {
            statements
                .drain(index + 1..)
                .filter_map(|statement| statement.comment())
                .collect()
        });
        comments.extend(comment);
        let choice = Choice {
            comments,
            at,
            last,
            said,
            echoes: false,
            body,
        };
        if group.is_some()
            && let Some(Statement {
                kind: StatementKind::Options(options),
                last: group_last,
                ..
            }) = statements.last_mut()
        {
            *group_last = last;
            options.choices.push(choice);
        } else {
            statements.push(Statement {
                from: at,
                at,
                last,
                kind: StatementKind::Options(Options {
                    choices: vec![choice],
                    can_be_passed: true,
                }),
            });
        }
    }

    /// Reads the branches of an `<<if>>`, and the comment after its `<<endif>>`.
    fn branches(
        &mut self,
        start: SourceLine<'a>,
        condition: &'a str,
    ) -> (Vec<Branch<'a>>, Option<Statement<'a>>) {
        let outer = self.open_levels;
        let mut branches = Vec::new();
        let mut comment = None;
        let (mut at, mut condition) = (start, Some(condition));
        loop {
            // In Recite, each branch is inside the one before.
            self.open_levels += 1;
            let mut body = Vec::from_iter(comment.take());
            self.statements(&mut body);
            branches.push(Branch {
                at,
                condition: condition.map(expression::condition),
                body,
            });
            let is_last = condition.is_none();
            let next = self.next_if(|token| matches!(token, Token::Line(_)));
            let Some(Token::Line(line)) = next else {
                if !self.gave_up {
                    let detail = if self.tokens.peek().is_some() {
                        "Yarn Spinner ends the option that this `<<if>>` is in before its \
                         `<<endif>>`. Check the indentation, and take out any blank lines."
                    } else {
                        "This `<<if>>` has no `<<endif>>`."
                    };
                    self.problems.push(Problem::new(start, detail));
                }
                break;
            };
            comment = line
                .comment
                .map(|comment| Statement::of_comment(line.at, comment));
            condition = match line.content {
                Content::Command(Command::ElseIf(condition)) => Some(condition),
                Content::Command(Command::Else) => None,
                _ => break,
            };
            at = line.at;
            if is_last {
                self.problems.push(Problem::new(
                    at,
                    "Nothing but `<<endif>>` can follow an `<<else>>`.",
                ));
            }
            if self.open_levels == MAX_NESTING {
                self.give_up(at);
                break;
            }
        }
        self.open_levels = outer;
        (branches, comment)
    }
}
