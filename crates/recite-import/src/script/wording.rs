//! Text with conditions in it, as a line for each case.
use super::Tool;
use super::expression::{Asks, Expression, Kind, Literal, Question};
use super::syntax::{Branch, Said, SourceLine, Statement, StatementKind};
use super::text::{Plural, Text};
use crate::{VariableAccess as Access, guidance::Advice};

/// The most versions of a line to write for the conditions in its text.
const MOST_VERSIONS: usize = 4;

/// The most cases to work out for a line, whether or not it says anything in them.
const MOST_CASES: usize = 64;

pub(crate) const TOO_MANY: &str = "This text has too many conditions. Write a line for each case.";

/// What a line says, which conditions can choose between.
pub(crate) enum Wording<'a> {
    Nothing,
    Always(Text),
    Either {
        condition: Expression<'a>,
        met: Box<Self>,
        otherwise: Box<Self>,
    },
}

/// A part of a line's text: `P`, or whichever parts the condition `C` chooses.
#[derive(Clone)]
pub(crate) enum Piece<P, C> {
    Said(P),
    Either {
        condition: C,
        met: Vec<Self>,
        otherwise: Vec<Self>,
    },
}

/// What tells one tool's text from another's.
pub(crate) trait Words<'a> {
    type Part: Clone;
    type Condition: Copy + PartialEq;

    fn tool(&self) -> &'static Tool;

    /// What `parts` say together, if anything.
    fn text(&self, parts: &[Self::Part]) -> Result<Option<Text>, Advice>;

    fn condition(&self, condition: Self::Condition) -> Result<Expression<'a>, Advice>;

    fn kind(&self, variable: &str) -> Option<Kind>;

    /// What `pieces` say in each case.
    fn wording(
        &self,
        pieces: Vec<Piece<Self::Part, Self::Condition>>,
    ) -> Result<Wording<'a>, Advice> {
        let mut left = Left {
            versions: MOST_VERSIONS,
            cases: MOST_CASES,
        };
        versions(self, pieces, &mut left)
    }
}

/// What's left before a line has too many conditions.
struct Left {
    versions: usize,
    cases: usize,
}

fn versions<'a, W: Words<'a> + ?Sized>(
    words: &W,
    mut pieces: Vec<Piece<W::Part, W::Condition>>,
    left: &mut Left,
) -> Result<Wording<'a>, Advice> {
    let is_either = |piece: &Piece<_, _>| matches!(piece, Piece::Either { .. });
    let at = pieces.iter().position(is_either);
    let Some((at, piece)) = at.map(|at| (at, pieces.remove(at))) else {
        left.cases = left.cases.checked_sub(1).ok_or(TOO_MANY)?;
        let parts = pieces.into_iter().filter_map(|piece| match piece {
            Piece::Said(part) => Some(part),
            Piece::Either { .. } => None,
        });
        let Some(text) = words.text(&parts.collect::<Vec<_>>())? else {
            return Ok(Wording::Nothing);
        };
        left.versions = left.versions.checked_sub(1).ok_or(TOO_MANY)?;
        return Ok(Wording::Always(text));
    };
    let Piece::Either {
        condition,
        met,
        otherwise,
    } = piece
    else {
        return Ok(Wording::Nothing);
    };
    let mut with = |middle: Vec<Piece<_, _>>, is_met| {
        let mut pieces = pieces.clone();
        pieces.splice(at..at, middle);
        versions(words, answered(pieces, condition, is_met), left)
    };
    let (met, otherwise) = (with(met, true)?, with(otherwise, false)?);
    let condition = words.condition(condition)?;
    Ok(match (count(words, &condition), met, otherwise) {
        (Some((count, is_one)), Wording::Always(met), Wording::Always(otherwise))
            if met.plural.is_none()
                && otherwise.plural.is_none()
                // Without its number, this is a choice between two texts.
                && [&met, &otherwise].iter().any(|text| text.shows(count)) =>
        {
            let (one, other) = if is_one {
                (met, otherwise)
            } else {
                (otherwise, met)
            };
            Wording::Always(plural(count.to_owned(), one, other).checked(words.tool())?)
        }
        (_, Wording::Always(met), Wording::Always(otherwise)) if met == otherwise => {
            Wording::Always(met)
        }
        (_, met, otherwise) => Wording::Either {
            condition,
            met: met.into(),
            otherwise: otherwise.into(),
        },
    })
}

/// `pieces` once `answer` is known to be met or not.
fn answered<P: Clone, C: Copy + PartialEq>(
    pieces: Vec<Piece<P, C>>,
    answer: C,
    is_met: bool,
) -> Vec<Piece<P, C>> {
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
fn count<'c, 'a, W: Words<'a> + ?Sized>(
    words: &W,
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
    let is_number = matches!(words.kind(variable), Some(Kind::Number | Kind::Count));
    (is_one && is_number).then_some((variable, is_met_by_one))
}

/// A line for one of something and for any other number.
fn plural(count: String, one: Text, other: Text) -> Text {
    let mut variables = one.variables;
    for variable in other.variables {
        if !variables.contains(&variable) {
            variables.push(variable);
        }
    }
    Text {
        speaker: one.speaker,
        text: one.text,
        plural: Some(Plural {
            text: other.text,
            count,
        }),
        variables,
        losses: one.losses,
    }
}

/// The line that `wording` is in each case, or none when it never says anything. `said` gives each
/// its tags.
pub(crate) fn worded<'a>(
    at: SourceLine<'a>,
    wording: Wording<'a>,
    said: &mut impl FnMut(Text) -> Said<'a>,
) -> Option<Statement<'a>> {
    let (condition, met, otherwise) = match wording {
        Wording::Nothing => return None,
        Wording::Always(text) => {
            let kind = StatementKind::Line(said(text).into());
            return Some(Statement::on(at, kind));
        }
        Wording::Either {
            condition,
            met,
            otherwise,
        } => (condition, met, otherwise),
    };
    let met = worded(at, *met, said);
    let otherwise = worded(at, *otherwise, said);
    let branch = |condition: Option<Expression<'a>>, body| Branch {
        at,
        condition: condition.map(Ok),
        body: vec![body],
    };
    let branches = match (met, otherwise) {
        (None, None) => return None,
        (None, Some(otherwise)) => vec![branch(Some(condition.negated()), otherwise)],
        (Some(met), None) => vec![branch(Some(condition), met)],
        (Some(met), Some(otherwise)) => {
            vec![branch(Some(condition), met), branch(None, otherwise)]
        }
    };
    Some(Statement::on(at, StatementKind::If(branches)))
}
