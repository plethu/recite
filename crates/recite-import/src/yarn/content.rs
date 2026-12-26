//! What one line of a body has.
use super::scan::{command, said};
use super::syntax::{Said, StatementKind};

pub(super) enum Content<'a> {
    Comment(&'a str),
    Command(Command<'a>),
    Option(Result<Said<'a>, String>),
    Line(Said<'a>),
    /// One line of a group that Yarn Spinner chooses from.
    GroupedLine,
    /// A command that starts or ends other statements, when it can't be read.
    Broken(String),
}

pub(super) enum Command<'a> {
    If(&'a str),
    ElseIf(&'a str),
    Else,
    EndIf,
    Open(Enclosing),
    Close(Enclosing),
    Statement(StatementKind<'a>),
}

/// Commands that go around others and that Recite doesn't have.
#[derive(Clone, Copy, Eq, PartialEq)]
pub(super) enum Enclosing {
    Once,
    Enum,
}

impl Enclosing {
    pub(super) const fn name(self) -> &'static str {
        match self {
            Self::Once => "once",
            Self::Enum => "enum",
        }
    }
}

/// What a line has, and the comment that follows it.
pub(super) fn content(text: &str) -> (Content<'_>, Option<&str>) {
    let text = text.trim();
    let read = if let Some(comment) = text.strip_prefix("//") {
        return (Content::Comment(comment.trim()), None);
    } else if let Some(option) = text.strip_prefix("->") {
        return match said(option.trim_start()) {
            Ok((said, comment)) => (Content::Option(Ok(said)), comment),
            Err(problem) => (Content::Option(Err(problem)), None),
        };
    } else if text.starts_with("=>") {
        return (Content::GroupedLine, None);
    } else if text.starts_with("<<") {
        command(text).map(|(command, comment)| (Content::Command(command), comment))
    } else {
        said(text).map(|(said, comment)| (Content::Line(said), comment))
    };
    read.unwrap_or_else(|problem| {
        let name = text.strip_prefix("<<").map(str::trim_start);
        let name = name.and_then(|command| {
            command
                .split(|character: char| !character.is_alphanumeric())
                .next()
        });
        let content = match name {
            Some("if" | "elseif" | "else" | "endif" | "once" | "endonce" | "enum" | "endenum") => {
                Content::Broken(problem)
            }
            _ => Content::Command(Command::Statement(StatementKind::Unsupported {
                detail: problem.into(),
                ends: matches!(name, Some("jump" | "stop")),
            })),
        };
        (content, None)
    })
}
