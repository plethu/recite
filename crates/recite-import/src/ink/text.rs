//! What an Ink line says, as Recite writes it.
use crate::{MigrationRemedy, guidance::Advice};
use std::borrow::Cow;

use super::INK;
use super::block::SEQUENCE;
use super::content::{Braced, read_braces};
use super::expression::Expressions;
use super::scan::{braced, depth, find, unescaped};
use crate::script::Tool;
use crate::script::expression::{Expression, Kind, Literal, Token, literal};
use crate::script::syntax::MAX_NESTING;
use crate::script::text::{Tags, Text};
use crate::script::wording::{self, TOO_MANY, Wording, Words as _};

/// A part of a line's text.
#[derive(Clone)]
pub(super) enum Part<'a> {
    Text(Cow<'a, str>),
    Variable(Cow<'a, str>),
}

type Piece<'a> = wording::Piece<Part<'a>, &'a str>;

pub(super) struct Words<'w, 's, 'a> {
    /// None where nothing says what the names in it are, so any expression is only a placeholder.
    pub(super) expressions: Option<Expressions<'s, 'a>>,
    pub(super) tags: &'w Tags<'w>,
}

impl<'a> wording::Words<'a> for Words<'_, '_, 'a> {
    type Part = Part<'a>;
    type Condition = &'a str;

    fn tool(&self) -> &'static Tool {
        &INK
    }

    fn text(&self, parts: &[Part<'a>]) -> Result<Option<Text>, Advice> {
        let is_blank = |part: &Part<'_>| matches!(part, Part::Text(text) if text.trim().is_empty());
        if parts.iter().all(is_blank) {
            return Ok(None);
        }
        Ok(Some(self.said(parts)?))
    }

    fn condition(&self, condition: &'a str) -> Result<Expression<'a>, Advice> {
        self.expressions.ok_or(TOO_MANY)?.condition(condition)
    }

    fn kind(&self, variable: &str) -> Option<Kind> {
        self.expressions?.story.kind(variable)
    }
}

impl<'a> Words<'_, '_, 'a> {
    /// Reads `texts`, which follow each other on one line.
    pub(super) fn read_all(&self, texts: &[&'a str]) -> Result<Wording<'a>, Advice> {
        let mut pieces = Vec::new();
        for text in texts {
            if depth(text) > MAX_NESTING {
                return Err(TOO_MANY.into());
            }
            self.read(text, &mut pieces)?;
        }
        self.wording(pieces)
    }

    fn read(&self, text: &'a str, pieces: &mut Vec<Piece<'a>>) -> Result<(), Advice> {
        let mut rest = text;
        loop {
            let end = find(rest, |rest| rest.starts_with('{') || rest.starts_with(GLUE));
            let (plain, special) = rest.split_at(end);
            if find(plain, |rest| rest.starts_with("->")) < plain.len() {
                return Err(JUMP.into());
            }
            if find(plain, |rest| rest.starts_with('#')) < plain.len() {
                return Err(TAG.into());
            }
            if !plain.is_empty() {
                pieces.push(Piece::Said(Part::Text(plain.into())));
            }
            if special.is_empty() {
                return Ok(());
            }
            if let Some(after) = special.strip_prefix(GLUE) {
                rest = after;
                continue;
            }
            let (inner, after) = braced(special).ok_or("This `{` has no `}`.")?;
            pieces.push(match read_braces(inner) {
                Braced::Sequence => return Err(Advice::with(SEQUENCE, MigrationRemedy::Sequence)),
                Braced::Unreadable => {
                    return Err("Use only one `|` in braces with a condition.".into());
                }
                Braced::Value(source) => Piece::Said(self.value(source)?),
                Braced::Either {
                    condition,
                    met,
                    otherwise,
                } => {
                    let inside = |text| {
                        let mut inside = Vec::new();
                        self.read(text, &mut inside).map(|()| inside)
                    };
                    Piece::Either {
                        condition,
                        met: inside(met)?,
                        otherwise: inside(otherwise.unwrap_or_default())?,
                    }
                }
            });
            rest = after;
        }
    }

    /// What braces around `source` show.
    fn value(&self, source: &'a str) -> Result<Part<'a>, Advice> {
        let Some(expressions) = self.expressions else {
            return Ok(Part::Variable("value".into()));
        };
        let tokens = expressions.tokens(source)?;
        if let [Token::Variable(variable)] = tokens.as_slice() {
            return Ok(Part::Variable(variable.clone()));
        }
        Ok(Part::Text(match literal(&tokens) {
            // The text is read as a line's, where a backslash is an escape.
            Some(Literal::Text(text)) => text.replace('\\', "\\\\").into(),
            Some(Literal::Number(number)) => as_shown(number).into(),
            Some(Literal::Boolean(value)) => value.to_string().into(),
            None => {
                return Err(Advice::with(
                    format!(
                        "Recite can only show a variable here. Work out `{source}` in your game."
                    ),
                    MigrationRemedy::Calculation,
                ));
            }
        }))
    }

    fn said(&self, parts: &[Part<'a>]) -> Result<Text, String> {
        let mut text = Text::default();
        let written = parts.iter().filter_map(|part| match part {
            Part::Text(text) => Some(text.as_ref()),
            Part::Variable(_) => None,
        });
        let written = unescaped(&written.collect::<String>());
        for part in parts {
            match part {
                Part::Text(plain) => self.plain(&mut text.text, plain, &written),
                Part::Variable(variable) => text.show(variable)?,
            }
        }
        text.text.truncate(text.text.trim_end().len());
        text.checked(&INK)
    }

    /// Writes `plain` after `text`. `line` is all that the line says.
    fn plain(&self, text: &mut String, plain: &str, line: &str) {
        let mut rest = plain;
        while let Some(character) = rest.chars().next() {
            let mut len = character.len_utf8();
            match character {
                '\\' => {
                    let escaped = rest[1..].chars().next();
                    if let Some(escaped) = escaped {
                        // An export escapes brackets, whether or not they're markup.
                        if let Some(tag) = self.tags.written(&rest[1..], line) {
                            text.push_str(&unescaped(tag));
                            len += tag.len();
                        } else {
                            self.tags.write_literal(text, escaped);
                            len += escaped.len_utf8();
                        }
                    }
                }
                // Ink shows any number of spaces as one.
                ' ' | '\t' => {
                    if !text.is_empty() && !text.ends_with(' ') {
                        text.push(' ');
                    }
                }
                _ => match self.tags.written(rest, line) {
                    Some(tag) => {
                        text.push_str(&unescaped(tag));
                        len = tag.len();
                    }
                    None => self.tags.write_literal(text, character),
                },
            }
            rest = &rest[len..];
        }
    }
}

/// `number` as Ink writes it, without zeros that make no difference.
fn as_shown(number: String) -> String {
    if number.contains('.') {
        let shown = number.parse::<f32>().map(|number| number.to_string());
        return shown.unwrap_or(number);
    }
    let shown = number.parse::<i32>().map(|number| number.to_string());
    shown.unwrap_or(number)
}

const JUMP: &str =
    "Recite can't jump partway through a line. Put the `->` on its own line, with its condition.";
const TAG: &str = "A tag in Recite can't have a condition. Write a line for each case.";

/// What joins a line to the one before or after it.
const GLUE: &str = "<>";

/// Whether `text` is joined to the line before it, and to the one after it.
pub(super) fn is_joined(text: &str) -> (bool, bool) {
    let text = text.trim();
    let ends = |text: &str| text.ends_with(GLUE);
    (
        text.starts_with(GLUE),
        ends(text) || text.ends_with('}') && ends(text.trim_end_matches('}').trim_end()),
    )
}
