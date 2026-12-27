//! What an Ink line says, as Recite writes it.
use std::borrow::Cow;

use recite_core::markup::is_tag_name_char;

use super::INK;
use super::block::SEQUENCE;
use super::content::{Braced, read_braces};
use super::expression::Expressions;
use super::scan::{braced, find, unescaped};
use super::story::Kind;
use crate::VariableAccess as Access;
use crate::script::expression::{Asks, Expression, Literal, Question, Token, literal};
use crate::script::syntax::Hashtag;
use crate::script::text::{Plural, Tags, Text, placeholder, shown};

/// What a line says, which a condition can choose between.
pub(super) enum Wording<'a> {
    Always(Text),
    Either {
        condition: Expression<'a>,
        met: Option<Text>,
        otherwise: Option<Text>,
    },
}

/// A part of a line's text.
enum Piece<'a> {
    Text(Cow<'a, str>),
    Variable(Cow<'a, str>),
}

/// The pieces of a line, up to a condition and after it.
#[derive(Default)]
struct Pieces<'a> {
    pieces: Vec<Piece<'a>>,
    choice: Option<Choice<'a>>,
}

struct Choice<'a> {
    condition: &'a str,
    /// How many pieces are before it.
    at: usize,
    met: Vec<Piece<'a>>,
    otherwise: Option<Vec<Piece<'a>>>,
}

pub(super) struct Words<'w, 's, 'a> {
    /// None where nothing says what the names in it are, so any expression is only a placeholder.
    pub(super) expressions: Option<Expressions<'s, 'a>>,
    pub(super) tags: &'w Tags<'w>,
}

impl<'a> Words<'_, '_, 'a> {
    /// Reads `texts`, which follow each other on one line.
    pub(super) fn wording(&self, texts: &[&'a str]) -> Result<Wording<'a>, String> {
        let mut read = Pieces::default();
        for text in texts {
            self.read(text, &mut read)?;
        }
        let Some(choice) = read.choice else {
            return self.text(&[&read.pieces]).map(Wording::Always);
        };
        let (before, after) = read.pieces.split_at(choice.at);
        let expressions = self.expressions.ok_or(ONE_CONDITION)?;
        let condition = expressions.condition(choice.condition)?;
        let with = |middle: &[Piece<'a>]| {
            let pieces = [before, middle, after];
            let is_silent = pieces
                .iter()
                .copied()
                .flatten()
                .all(|piece| matches!(piece, Piece::Text(text) if text.trim().is_empty()));
            (!is_silent).then(|| self.text(&pieces)).transpose()
        };
        let met = with(&choice.met)?;
        let otherwise = with(choice.otherwise.as_deref().unwrap_or_default())?;
        Ok(match (count(expressions, &condition), met, otherwise) {
            (Some((count, is_one)), Some(met), Some(otherwise)) => {
                let (one, other) = if is_one {
                    (met, otherwise)
                } else {
                    (otherwise, met)
                };
                Wording::Always(plural(count.to_owned(), one, other)?)
            }
            (_, met, otherwise) => Wording::Either {
                condition,
                met,
                otherwise,
            },
        })
    }

    fn read(&self, text: &'a str, read: &mut Pieces<'a>) -> Result<(), String> {
        let mut rest = text;
        loop {
            let end = find(rest, |rest| rest.starts_with('{'));
            let (plain, group) = rest.split_at(end);
            if find(plain, |rest| rest.starts_with("<>")) < plain.len() {
                return Err(
                    "Recite can't join lines with `<>`. Put the text on one line.".to_owned(),
                );
            }
            if !plain.is_empty() {
                read.pieces.push(Piece::Text(plain.into()));
            }
            if group.is_empty() {
                return Ok(());
            }
            let (inner, after) = braced(group).ok_or("This `{` has no `}`.")?;
            match read_braces(inner) {
                Braced::Sequence => return Err(SEQUENCE.to_owned()),
                Braced::Unreadable => {
                    return Err("Only one `|` can be in a condition's braces.".to_owned());
                }
                Braced::Value(source) => read.pieces.push(self.value(source)?),
                Braced::Either {
                    condition,
                    met,
                    otherwise,
                } => {
                    let inside = |text| {
                        let mut inside = Pieces::default();
                        self.read(text, &mut inside)?;
                        match inside.choice {
                            None => Ok(inside.pieces),
                            Some(_) => Err(ONE_CONDITION.to_owned()),
                        }
                    };
                    let choice = Choice {
                        condition,
                        at: read.pieces.len(),
                        met: inside(met)?,
                        otherwise: otherwise.map(inside).transpose()?,
                    };
                    if read.choice.replace(choice).is_some() {
                        return Err(ONE_CONDITION.to_owned());
                    }
                }
            }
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
            Some(Literal::Number(number)) => number.into(),
            Some(Literal::Boolean(value)) => value.to_string().into(),
            None => {
                return Err(format!(
                    "Recite can only show a variable here, not `{source}`."
                ));
            }
        }))
    }

    fn text(&self, pieces: &[&[Piece<'a>]]) -> Result<Text, String> {
        let mut text = Text::default();
        let all = pieces.iter().copied().flatten();
        let written = all.clone().filter_map(|piece| match piece {
            Piece::Text(text) => Some(text.as_ref()),
            Piece::Variable(_) => None,
        });
        let written = written.collect::<String>();
        for piece in all {
            match piece {
                Piece::Text(plain) => self.plain(&mut text.text, plain, &written),
                Piece::Variable(variable) => {
                    text.text.extend(["{", &placeholder(variable)?, "}"]);
                    if !text.variables.iter().any(|known| known == variable) {
                        text.variables.push(variable.to_string());
                    }
                }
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
                character if character.is_whitespace() => {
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

const ONE_CONDITION: &str =
    "A line in Recite can't have several conditions in its text. Write a line for each case.";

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

/// The tags in `source`, which starts with a `#`.
pub(super) fn hashtags(source: &str) -> Vec<Hashtag<'_>> {
    let mut hashtags = Vec::new();
    let mut rest = source;
    while let Some(tag) = rest.strip_prefix('#') {
        let end = find(tag, |rest| rest.starts_with('#'));
        let written = tag[..end].trim();
        rest = &tag[end..];
        if written.is_empty() {
            continue;
        }
        let (key, value) = match written.split_once(':') {
            Some((key, value)) => (key.trim(), value.trim()),
            None => (written, "true"),
        };
        // What braces show can change, and metadata can't.
        let is_fixed = find(written, |rest| rest.starts_with('{')) == written.len();
        hashtags.push(Hashtag {
            key: if is_fixed {
                unescaped(key).into()
            } else {
                Cow::Borrowed("")
            },
            value: unescaped(value).into(),
            written,
        });
    }
    hashtags
}
