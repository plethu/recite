//! Where the parts of a line start and end.
use crate::{MigrationRemedy, guidance::Advice};
use std::borrow::Cow;

use super::content::{Command, Enclosing};
use super::{expression, text, words};
use crate::export::YARN_COMMANDS;
use crate::script::syntax::{Hashtag, Said, StatementKind};
use crate::script::text::Tags;

pub(crate) fn ends_hashtag(character: char) -> bool {
    character.is_whitespace() || character == '#'
}

/// Reads the text of a line or option, then its condition, hashtags and comment.
pub(super) fn said<'a>(
    text: &'a str,
    tags: &Tags<'_>,
) -> Result<(Said<'a>, Option<&'a str>), Advice> {
    let end = text_end(text);
    let mut said = Said {
        text: text::read(text[..end].trim_end(), tags),
        condition: None,
        id: None,
        hashtags: Vec::new(),
    };
    let mut rest = &text[end..];
    loop {
        rest = rest.trim_start();
        if rest.is_empty() {
            return Ok((said, None));
        } else if let Some(comment) = rest.strip_prefix("//") {
            return Ok((said, Some(comment.trim())));
        } else if let Some(hashtag) = rest.strip_prefix('#') {
            let end = hashtag.find(ends_hashtag).unwrap_or(hashtag.len());
            let written = &hashtag[..end];
            let (key, value) = written.split_once(':').unwrap_or((written, "true"));
            match key {
                "line" => {
                    let id = written.strip_prefix("line:").map(Cow::Borrowed);
                    said.id = said.id.or(id);
                }
                "lastline" => {}
                "shadow" => {
                    said.text = Err(
                        "Recite can't reuse a line with `#shadow:`. Take out the tag \
                         to give this line its own ID."
                            .into(),
                    );
                }
                _ => said.hashtags.push(Hashtag {
                    key: key.into(),
                    value: value.into(),
                    written,
                }),
            }
            rest = &hashtag[end..];
        } else if rest.starts_with("<<") {
            let (inner, after) = delimited(rest)?;
            let Some(condition) = keyword(inner, "if") else {
                if keyword(inner, "once").is_some() {
                    return Err(Enclosing::Once.instead());
                }
                return Err(
                    format!("`<<{inner}>>` can't be on the same line as text in Recite.").into(),
                );
            };
            if said
                .condition
                .replace(expression::condition(condition))
                .is_some()
            {
                return Err("A line or option can only have one condition.".into());
            }
            rest = after;
        } else {
            return Err("Text can't follow a command or hashtag.".into());
        }
    }
}

/// Reads a command, and the comment after it.
pub(super) fn command(text: &str) -> Result<(Command<'_>, Option<&str>), Advice> {
    let (inner, after) = delimited(text)?;
    let comment = match after.trim_start() {
        "" => None,
        after => Some(
            after
                .strip_prefix("//")
                .ok_or("Text can't follow a command.")?
                .trim(),
        ),
    };
    let name = inner.split_whitespace().next().unwrap_or_default();
    let rest = inner[name.len()..].trim();
    if rest.starts_with(|character: char| character.is_alphanumeric() || character == '_')
        && matches!(name, "else" | "endif" | "stop")
    {
        return Err(format!(
            "Nothing can follow `{name}` in `<<{inner}>>`. A second condition starts with \
             `<<elseif`."
        )
        .into());
    }
    let command = match name {
        "if" => Command::If(rest),
        "elseif" => Command::ElseIf(rest),
        "else" => Command::Else,
        "endif" => Command::EndIf,
        "jump" if rest.starts_with('{') => Command::statement(StatementKind::Unsupported {
            detail: Advice::with(
                "Recite can't jump to a variable. Write a jump to each node it can go to, \
                     with a condition for each.",
                MigrationRemedy::ComputedJump,
            ),
            ends: true,
        }),
        "return" => Command::statement(StatementKind::Unsupported {
            detail: Advice::with(
                "Recite has no detours. Replace `<<return>>` with a jump to where the story \
                     continues.",
                MigrationRemedy::Detour,
            ),
            ends: true,
        }),
        "once" => Command::Open(Enclosing::Once),
        "endonce" => Command::Close(Enclosing::Once),
        "enum" => Command::Open(Enclosing::Enum),
        "endenum" => Command::Close(Enclosing::Enum),
        "jump" => Command::statement(StatementKind::Jump(rest.into())),
        "stop" => Command::statement(StatementKind::Stop),
        "declare" => Command::statement(StatementKind::Declare(expression::declaration(rest))),
        "set" => Command::statement(StatementKind::Set(expression::assignment(rest))),
        "local" => return Err("Recite has no local variables. Use `<<set>>` instead.".into()),
        "" => return Err("This command is empty.".into()),
        "detour" => {
            return Err(Advice::with(
                "Recite has no detours. Put what comes next in a new node, and jump to it \
                 at the end of the detour.",
                MigrationRemedy::Detour,
            ));
        }
        _ if YARN_COMMANDS.contains(&name) => {
            return Err(format!("`<<{name}>>` can't be on its own.").into());
        }
        _ => Command::statement(StatementKind::Effect(words::effect(inner))),
    };
    Ok((command, comment))
}

/// What follows `word` in a command that starts with it.
fn keyword<'a>(command: &'a str, word: &str) -> Option<&'a str> {
    command
        .strip_prefix(word)
        .filter(|rest| rest.is_empty() || !rest.starts_with(char::is_alphanumeric))
        .map(str::trim)
}

pub(super) fn text_end(text: &str) -> usize {
    let mut at = 0;
    while let Some(character) = text[at..].chars().next() {
        let rest = &text[at..];
        if character == '#' || rest.starts_with("//") || rest.starts_with("<<") {
            return at;
        }
        at += match character {
            '\\' => 1 + rest[1..].chars().next().map_or(0, char::len_utf8),
            '{' => expression_len(rest),
            _ => character.len_utf8(),
        };
    }
    at
}

/// What's inside the `<<` and `>>` at the start of `text`, and what follows them.
fn delimited(text: &str) -> Result<(&str, &str), String> {
    let inner = &text[2..];
    let is_expression = ["if", "elseif", "declare", "set"]
        .iter()
        .any(|word| keyword(inner.trim_start(), word).is_some());
    let mut at = 0;
    while let Some(character) = inner[at..].chars().next() {
        let rest = &inner[at..];
        if let Some(after) = rest.strip_prefix(">>") {
            return Ok((inner[..at].trim(), after));
        }
        at += match character {
            '{' => expression_len(rest),
            '"' if is_expression => string_len(rest),
            _ => character.len_utf8(),
        };
    }
    Err("This command has no `>>`.".to_owned())
}

/// The length of the `{expression}` at the start of `text`.
pub(super) fn expression_len(text: &str) -> usize {
    let mut at = 1;
    while let Some(character) = text[at..].chars().next() {
        at += match character {
            '}' => return at + 1,
            '"' => string_len(&text[at..]),
            _ => character.len_utf8(),
        };
    }
    text.len()
}

/// The length of the quoted string at the start of `text`.
pub(super) fn string_len(text: &str) -> usize {
    let mut is_escaped = false;
    for (index, character) in text.char_indices().skip(1) {
        match character {
            _ if is_escaped => is_escaped = false,
            '\\' => is_escaped = true,
            '"' => return index + 1,
            _ => {}
        }
    }
    text.len()
}
