//! What one line of a body has.
use super::scan::{command, said};
use crate::script::syntax::{Said, StatementKind};
use crate::script::text::Tags;
use crate::{MigrationRemedy, guidance::Advice};

pub(super) enum Content<'a> {
    Comment(&'a str),
    Command(Command<'a>),
    Option(Result<Said<'a>, Advice>),
    Line(Said<'a>),
    /// One line of a group that Yarn Spinner chooses from.
    GroupedLine,
    /// A command that starts or ends other statements, when it can't be read.
    Broken(Advice),
}

pub(super) enum Command<'a> {
    If(&'a str),
    ElseIf(&'a str),
    Else,
    EndIf,
    Open(Enclosing),
    Close(Enclosing),
    Statement(Box<StatementKind<'a>>),
}

impl<'a> Command<'a> {
    pub(super) fn statement(kind: StatementKind<'a>) -> Self {
        Self::Statement(Box::new(kind))
    }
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

    pub(super) fn instead(self) -> Advice {
        match self {
            Self::Once => Advice::with(
                "Recite has no `<<once>>`. Use a condition to check whether these lines have \
                 played.",
                MigrationRemedy::Once,
            ),
            Self::Enum => "Recite has no enums. Use text or numbers for the values instead.".into(),
        }
    }
}

/// What a line has, and the comment that follows it.
pub(super) fn content<'a>(text: &'a str, tags: &Tags<'_>) -> (Content<'a>, Option<&'a str>) {
    let text = text.trim();
    let read = if let Some(comment) = text.strip_prefix("//") {
        return (Content::Comment(comment.trim()), None);
    } else if let Some(option) = text.strip_prefix("->") {
        return match said(option.trim_start(), tags) {
            Ok((said, comment)) => (Content::Option(Ok(said)), comment),
            Err(problem) => (Content::Option(Err(problem.into())), None),
        };
    } else if text.starts_with("=>") {
        return (Content::GroupedLine, None);
    } else if text.starts_with("<<") {
        command(text).map(|(command, comment)| (Content::Command(command), comment))
    } else {
        said(text, tags)
            .map(|(said, comment)| (Content::Line(said), comment))
            .map_err(Advice::from)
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
            _ => Content::Command(Command::statement(StatementKind::Unsupported {
                detail: problem,
                ends: matches!(name, Some("jump" | "stop")),
            })),
        };
        (content, None)
    })
}
