//! Yarn files as nodes, and nodes as statements.
use std::iter::Peekable;
use std::vec::IntoIter;

use super::layout::{Layout, layout};
use super::scan::{command, said};
use super::syntax::{
    Branch, Choice, Header, Node, Said, Script, SourceLine, Statement, StatementKind,
};
use super::{MAX_NESTING, Problem};

pub(super) fn parse(source: &str) -> Script<'_> {
    let mut script = Script::default();
    let mut lines = lines(source);
    let mut title = None;
    let mut headers = Vec::new();
    // Comments outside a body go at the start of the next one.
    let mut comments = Vec::new();
    while let Some(line) = lines.next() {
        let text = line.text.trim();
        if text == "---" {
            let mut body = Vec::new();
            let is_closed = loop {
                match lines.next() {
                    Some(line) if line.text.trim() == "===" => break true,
                    Some(line) => body.push(line),
                    None => break false,
                }
            };
            let headers = std::mem::take(&mut headers);
            let Some(Header { value, at, .. }) = title.take() else {
                script
                    .broken
                    .push(Problem::new(line, "This Yarn node has no title."));
                continue;
            };
            if !is_closed {
                script
                    .broken
                    .push(Problem::new(at, "This Yarn node has no `===` after it."));
                continue;
            }
            let (body, problems) = Reader::read(&body, std::mem::take(&mut comments));
            script.nodes.push(Node {
                title: value,
                at,
                headers,
                body,
                problems,
            });
        } else if let Some(comment) = text.strip_prefix("//") {
            if script.nodes.is_empty() {
                script.comments.push(comment.trim());
            } else {
                comments.push(comment_statement(line, comment.trim()));
            }
        } else if let Some((key, value)) = text.split_once(':') {
            let (value, comment) = match value.split_once("//") {
                Some((value, comment)) => (value, Some(comment.trim())),
                None => (value, None),
            };
            comments.extend(comment.map(|comment| comment_statement(line, comment)));
            let header = Header {
                key: key.trim(),
                value: value.trim(),
                at: line,
            };
            if header.key == "title" {
                title = Some(header);
            } else {
                headers.push(header);
            }
        } else if !text.is_empty() {
            let detail = if text.starts_with('#') {
                "Recite has no tags for a whole file."
            } else {
                "This isn't part of a Yarn node."
            };
            script.broken.push(Problem::new(line, detail));
        }
    }
    if let Some(Header { at, .. }) = title.or(headers.pop()) {
        script
            .broken
            .push(Problem::new(at, "This Yarn node has no `---` and `===`."));
    }
    if let Some(last) = script.nodes.last_mut() {
        last.body.append(&mut comments);
    }
    script
}

/// Yarn also ends a line at a carriage return on its own.
fn lines(source: &str) -> impl Iterator<Item = SourceLine<'_>> {
    source
        .split('\n')
        .flat_map(|line| line.trim_suffix('\r').split('\r'))
        .enumerate()
        .map(|(index, text)| SourceLine {
            line_number: index + 1,
            text,
        })
}

const fn comment_statement<'a>(at: SourceLine<'a>, comment: &'a str) -> Statement<'a> {
    Statement {
        at,
        kind: StatementKind::Comment(comment),
    }
}

/// What one line of a body has.
enum Content<'a> {
    Comment(&'a str),
    Command(Command<'a>),
    Option(Said<'a>),
    Line(Said<'a>),
}

pub(super) enum Command<'a> {
    If(&'a str),
    ElseIf(&'a str),
    Else,
    EndIf,
    /// Closes something Recite doesn't have.
    Closing,
    Statement(StatementKind<'a>),
}

struct BodyLine<'a> {
    at: SourceLine<'a>,
    content: Content<'a>,
    /// What follows it after `//`.
    comment: Option<&'a str>,
}

enum Token<'a> {
    Line(BodyLine<'a>),
    Indent,
    Dedent,
    GroupEnd,
}

struct Reader<'a> {
    tokens: Peekable<IntoIter<Token<'a>>>,
    open_levels: usize,
    /// Whether the rest of the node was skipped.
    gave_up: bool,
    problems: Vec<Problem<'a>>,
}

impl<'a> Reader<'a> {
    /// Reads a node's body, to follow `statements`.
    fn read(
        body: &[SourceLine<'a>],
        mut statements: Vec<Statement<'a>>,
    ) -> (Vec<Statement<'a>>, Vec<Problem<'a>>) {
        let mut problems = Vec::new();
        let mut tokens = Vec::with_capacity(body.len());
        for part in layout(body) {
            tokens.push(match part {
                Layout::Indent => Token::Indent,
                Layout::Dedent => Token::Dedent,
                Layout::GroupEnd => Token::GroupEnd,
                Layout::Line(at) => match content(at.text) {
                    Ok((content, comment)) => Token::Line(BodyLine {
                        at,
                        content,
                        comment,
                    }),
                    Err(detail) => {
                        problems.push(Problem::new(at, detail));
                        continue;
                    }
                },
            });
        }
        let mut reader = Self {
            tokens: tokens.into_iter().peekable(),
            open_levels: 0,
            gave_up: false,
            problems,
        };
        reader.statements(&mut statements);
        while let Some(token) = reader.tokens.next() {
            if let Token::Line(line) = token {
                reader
                    .problems
                    .push(Problem::new(line.at, "No `<<if>>` is open here."));
            }
            reader.statements(&mut statements);
        }
        (statements, reader.problems)
    }

    /// Reads statements up to the end of an option's body, or an `<<else>>` or `<<endif>>`.
    fn statements(&mut self, statements: &mut Vec<Statement<'a>>) {
        let mut in_group = false;
        loop {
            let token = self.tokens.next_if(|token| match token {
                Token::Dedent => false,
                Token::Line(line) => !matches!(
                    line.content,
                    Content::Command(Command::ElseIf(_) | Command::Else | Command::EndIf)
                ),
                Token::Indent | Token::GroupEnd => true,
            });
            let line = match token {
                None => return,
                Some(Token::Line(line)) => line,
                Some(Token::Indent) => {
                    self.statements(statements);
                    self.tokens.next_if(|token| matches!(token, Token::Dedent));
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
                Content::Option(_) | Content::Command(Command::If(_))
            ) && self.open_levels == MAX_NESTING
            {
                self.give_up(at);
                return;
            }
            if let Content::Option(said) = line.content {
                self.option(at, said, line.comment, in_group, statements);
                in_group = true;
                continue;
            }
            statements.extend(line.comment.map(|comment| comment_statement(at, comment)));
            let kind = match line.content {
                Content::Comment(comment) => StatementKind::Comment(comment),
                Content::Line(said) => StatementKind::Line(said),
                Content::Command(Command::Statement(kind)) => kind,
                Content::Command(Command::If(condition)) => {
                    let (branches, comment) = self.branches(at, condition);
                    statements.push(Statement {
                        at,
                        kind: StatementKind::If(branches),
                    });
                    statements.extend(comment);
                    continue;
                }
                Content::Option(_) | Content::Command(_) => continue,
            };
            statements.push(Statement { at, kind });
        }
    }

    fn give_up(&mut self, at: SourceLine<'a>) {
        self.gave_up = true;
        self.tokens = Vec::new().into_iter().peekable();
        self.problems.push(Problem::new(
            at,
            format!("This is nested more than {MAX_NESTING} deep."),
        ));
    }

    /// Reads an option's body, and adds the option to the group it's in.
    fn option(
        &mut self,
        at: SourceLine<'a>,
        said: Said<'a>,
        comment: Option<&'a str>,
        in_group: bool,
        statements: &mut Vec<Statement<'a>>,
    ) {
        let mut body = Vec::new();
        let starts_body = self.tokens.next_if(|token| matches!(token, Token::Indent));
        if starts_body.is_some() {
            self.open_levels += 1;
            self.statements(&mut body);
            self.open_levels -= 1;
            self.tokens.next_if(|token| matches!(token, Token::Dedent));
        }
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
            said,
            body,
        };
        if group.is_some()
            && let Some(Statement {
                kind: StatementKind::Options(choices),
                ..
            }) = statements.last_mut()
        {
            choices.push(choice);
        } else {
            statements.push(Statement {
                at,
                kind: StatementKind::Options(vec![choice]),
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
                condition,
                body,
            });
            let is_last = condition.is_none();
            let next = self.tokens.next_if(|token| matches!(token, Token::Line(_)));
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
                .map(|comment| comment_statement(line.at, comment));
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

/// What a line has, and the comment that follows it.
fn content(text: &str) -> Result<(Content<'_>, Option<&str>), String> {
    let text = text.trim();
    if let Some(comment) = text.strip_prefix("//") {
        Ok((Content::Comment(comment.trim()), None))
    } else if text.starts_with("<<") {
        command(text).map(|(command, comment)| (Content::Command(command), comment))
    } else if let Some(option) = text.strip_prefix("->") {
        said(option.trim_start()).map(|(said, comment)| (Content::Option(said), comment))
    } else if text.starts_with("=>") {
        Err("Recite has no line groups. Use a condition to choose between lines.".to_owned())
    } else {
        said(text).map(|(said, comment)| (Content::Line(said), comment))
    }
}
