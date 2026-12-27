//! What an Ink line says, as Recite writes it.
use std::borrow::Cow;

use recite_core::markup::is_tag_name_char;

use super::INK;
use super::block::SEQUENCE;
use super::content::{Braced, read_braces};
use super::expression::Expressions;
use super::scan::{braced, depth, find, unescaped};
use super::story::Kind;
use crate::VariableAccess as Access;
use crate::script::expression::{Asks, Expression, Literal, Question, Token, literal};
use crate::script::syntax::MAX_NESTING;
use crate::script::text::{Plural, Tags, Text, placeholder, shown};

/// The most versions of a line to write for the conditions in its text.
const MOST_VERSIONS: usize = 4;

/// The most cases to work out for a line, whether or not it says anything in them.
const MOST_CASES: usize = 64;

/// What's left before a line has too many conditions.
struct Left {
    versions: usize,
    cases: usize,
}

/// What a line says, which conditions can choose between.
pub(super) enum Wording<'a> {
    Nothing,
    Always(Text),
    Either {
        condition: Expression<'a>,
        met: Box<Self>,
        otherwise: Box<Self>,
    },
}

/// A part of a line's text.
#[derive(Clone)]
enum Piece<'a> {
    Text(Cow<'a, str>),
    Variable(Cow<'a, str>),
    Either {
        condition: &'a str,
        met: Vec<Self>,
        otherwise: Vec<Self>,
    },
}

pub(super) struct Words<'w, 's, 'a> {
    /// None where nothing says what the names in it are, so any expression is only a placeholder.
    pub(super) expressions: Option<Expressions<'s, 'a>>,
    pub(super) tags: &'w Tags<'w>,
}

impl<'a> Words<'_, '_, 'a> {
    /// Reads `texts`, which follow each other on one line.
    pub(super) fn wording(&self, texts: &[&'a str]) -> Result<Wording<'a>, String> {
        let mut pieces = Vec::new();
        for text in texts {
            if depth(text) > MAX_NESTING {
                return Err(CONDITIONS.to_owned());
            }
            self.read(text, &mut pieces)?;
        }
        let mut left = Left {
            versions: MOST_VERSIONS,
            cases: MOST_CASES,
        };
        self.versions(pieces, &mut left)
    }

    /// What `pieces` say in each case.
    fn versions(&self, mut pieces: Vec<Piece<'a>>, left: &mut Left) -> Result<Wording<'a>, String> {
        let is_either = |piece: &Piece<'_>| matches!(piece, Piece::Either { .. });
        let at = pieces.iter().position(is_either);
        let Some((at, piece)) = at.map(|at| (at, pieces.remove(at))) else {
            left.cases = left.cases.checked_sub(1).ok_or(CONDITIONS)?;
            let is_blank =
                |piece: &Piece<'_>| matches!(piece, Piece::Text(text) if text.trim().is_empty());
            if pieces.iter().all(is_blank) {
                return Ok(Wording::Nothing);
            }
            left.versions = left.versions.checked_sub(1).ok_or(CONDITIONS)?;
            return self.text(&pieces).map(Wording::Always);
        };
        let Piece::Either {
            condition,
            met,
            otherwise,
        } = piece
        else {
            return Ok(Wording::Nothing);
        };
        let mut with = |middle: Vec<Piece<'a>>, is_met| {
            let mut pieces = pieces.clone();
            pieces.splice(at..at, middle);
            self.versions(answered(pieces, condition, is_met), left)
        };
        let (met, otherwise) = (with(met, true)?, with(otherwise, false)?);
        let expressions = self.expressions.ok_or(CONDITIONS)?;
        let condition = expressions.condition(condition)?;
        Ok(match (count(expressions, &condition), met, otherwise) {
            (Some((count, is_one)), Wording::Always(met), Wording::Always(otherwise))
                if met.plural.is_none() && otherwise.plural.is_none() =>
            {
                let (one, other) = if is_one {
                    (met, otherwise)
                } else {
                    (otherwise, met)
                };
                Wording::Always(plural(count.to_owned(), one, other)?)
            }
            (_, met, otherwise) => Wording::Either {
                condition,
                met: met.into(),
                otherwise: otherwise.into(),
            },
        })
    }

    fn read(&self, text: &'a str, pieces: &mut Vec<Piece<'a>>) -> Result<(), String> {
        let mut rest = text;
        loop {
            let end = find(rest, |rest| rest.starts_with('{') || rest.starts_with(GLUE));
            let (plain, special) = rest.split_at(end);
            if find(plain, |rest| rest.starts_with("->")) < plain.len() {
                return Err(JUMP.to_owned());
            }
            if find(plain, |rest| rest.starts_with('#')) < plain.len() {
                return Err(TAG.to_owned());
            }
            if !plain.is_empty() {
                pieces.push(Piece::Text(plain.into()));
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
                Braced::Sequence => return Err(SEQUENCE.to_owned()),
                Braced::Unreadable => {
                    return Err("Only one `|` can be in a condition's braces.".to_owned());
                }
                Braced::Value(source) => self.value(source)?,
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
    fn value(&self, source: &'a str) -> Result<Piece<'a>, String> {
        let Some(expressions) = self.expressions else {
            return Ok(Piece::Variable("value".into()));
        };
        let tokens = expressions.tokens(source)?;
        if let [Token::Variable(variable)] = tokens.as_slice() {
            return Ok(Piece::Variable(variable.clone()));
        }
        Ok(Piece::Text(match literal(&tokens) {
            // The text is read as a line's, where a backslash is an escape.
            Some(Literal::Text(text)) => text.replace('\\', "\\\\").into(),
            Some(Literal::Number(number)) => as_shown(number).into(),
            Some(Literal::Boolean(value)) => value.to_string().into(),
            None => {
                return Err(format!(
                    "Recite can only show a variable here, not `{source}`."
                ));
            }
        }))
    }

    fn text(&self, pieces: &[Piece<'a>]) -> Result<Text, String> {
        let mut text = Text::default();
        let written = pieces.iter().filter_map(|piece| match piece {
            Piece::Text(text) => Some(text.as_ref()),
            Piece::Variable(_) | Piece::Either { .. } => None,
        });
        let written = written.collect::<String>();
        for piece in pieces {
            match piece {
                Piece::Text(plain) => self.plain(&mut text.text, plain, &written),
                Piece::Variable(variable) => {
                    text.text.extend(["{", &placeholder(variable)?, "}"]);
                    if !text.variables.iter().any(|known| known == variable) {
                        text.variables.push(variable.to_string());
                    }
                }
                Piece::Either { .. } => {}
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
                        if let Some(tag) = self.markup(&rest[1..], line) {
                            text.push_str(&unescaped(tag));
                            len += tag.len();
                        } else {
                            shown(text, escaped);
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
                _ => match self.markup(rest, line) {
                    Some(tag) => {
                        text.push_str(&unescaped(tag));
                        len = tag.len();
                    }
                    None => shown(text, character),
                },
            }
            rest = &rest[len..];
        }
    }

    /// The markup tag at the start of `text`, when it's one of the project's. Without a schema, it's
    /// one that `line` both opens and closes.
    fn markup<'t>(&self, text: &'t str, line: &str) -> Option<&'t str> {
        let inner = text.strip_prefix('[')?;
        let tag = &text[..text.find(']')? + 1];
        let inner = inner.trim_start_matches('/');
        let end = inner.find(|character| !is_tag_name_char(character))?;
        let name = &inner[..end];
        let is_known = match self.tags.markup() {
            Some(markup) => markup.contains_key(name),
            None => {
                let line = unescaped(line);
                let opens = [']', ' ', '='].map(|end| format!("[{name}{end}"));
                name.is_ascii()
                    && !name.is_empty()
                    && line.contains(&format!("[/{name}]"))
                    && opens.iter().any(|open| line.contains(open.as_str()))
            }
        };
        is_known.then_some(tag)
    }
}

/// `pieces` once `answer` is known to be met or not.
fn answered<'a>(pieces: Vec<Piece<'a>>, answer: &str, is_met: bool) -> Vec<Piece<'a>> {
    let mut known = Vec::with_capacity(pieces.len());
    for piece in pieces {
        match piece {
            Piece::Either {
                condition,
                met,
                otherwise,
            } if condition == answer => {
                let pieces = if is_met { met } else { otherwise };
                known.append(&mut answered(pieces, answer, is_met));
            }
            Piece::Either {
                condition,
                met,
                otherwise,
            } => known.push(Piece::Either {
                condition,
                met: answered(met, answer, is_met),
                otherwise: answered(otherwise, answer, is_met),
            }),
            piece => known.push(piece),
        }
    }
    known
}

/// The variable that `condition` compares with 1, which is how a plural is chosen, and whether
/// it has to be 1.
fn count<'c>(
    expressions: Expressions<'_, '_>,
    condition: &'c Expression<'_>,
) -> Option<(&'c str, bool)> {
    let (question, is_met_by_one) = match condition {
        Expression::Not(inner) => (&**inner, false),
        condition => (condition, true),
    };
    let Expression::Variable(Question { variable, asks }) = question else {
        return None;
    };
    let is_one = matches!(asks, Asks::Compares(Access::Is, Literal::Number(one)) if one == "1");
    let kind = expressions.story.kind(variable);
    let is_number = matches!(kind, Some(Kind::Number | Kind::Count));
    (is_one && is_number).then_some((variable, is_met_by_one))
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

const JUMP: &str = "A line in Recite can't jump partway through its text. Put the `->` on a line of \
                    its own, with its condition.";
const TAG: &str = "A tag in Recite can't have a condition. Write a line for each case.";
const CONDITIONS: &str = "This text has too many conditions. Write a line for each case.";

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

/// A line for one of something and for any other number.
fn plural(count: String, one: Text, other: Text) -> Result<Text, String> {
    let mut variables = one.variables;
    for variable in other.variables {
        if !variables.contains(&variable) {
            variables.push(variable);
        }
    }
    let text = Text {
        text: one.text,
        plural: Some(Plural {
            text: other.text,
            count,
        }),
        variables,
        ..Text::default()
    };
    text.checked(&INK)
}
