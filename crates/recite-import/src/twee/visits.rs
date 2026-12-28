//! What a story asks about the passages that have already played, which Twine keeps count of.
//!
//! In Recite the game remembers, so each becomes a variable that changes where the passage starts.
use std::borrow::Cow;
use std::collections::BTreeMap;
use std::ops::Range;

use super::expression::tokens;
use crate::names::{TakenNames, source_name};
use crate::script::expression::{Assignment, Kind, Literal, Token};
use crate::script::syntax::{SourceLine, Statement, StatementKind};

#[derive(Default)]
pub(super) struct Visits {
    /// Whether anything needs to know how often each passage has played.
    asked: BTreeMap<String, bool>,
    /// By the passage's title.
    variables: BTreeMap<String, Visited>,
    /// By the variable's name.
    kinds: BTreeMap<String, Kind>,
}

#[derive(Clone)]
struct Visited {
    variable: String,
    kind: Kind,
}

/// A question about a visit in an expression.
struct Asked<'a> {
    tokens: Range<usize>,
    title: Cow<'a, str>,
    /// Whether the visit that's going on doesn't count.
    is_before: bool,
}

impl Visits {
    /// Notes what `source`, in the passage called `title`, asks. `is_worth` is whether what matters
    /// is the value of all of it.
    pub(super) fn note(&mut self, title: &str, source: &str, is_worth: bool) {
        let tokens = tokens(source).unwrap_or_default();
        for asked in find(title, &tokens) {
            let before = asked.tokens.start.checked_sub(1);
            let is_compared = [before, Some(asked.tokens.end)]
                .into_iter()
                .flatten()
                .filter_map(|index| tokens.get(index))
                .any(needs_count);
            let is_all = is_worth && asked.tokens.len() == tokens.len();
            let is_here = asked.is_before && asked.title == title;
            *self.asked.entry(asked.title.into_owned()).or_default() |=
                is_compared || is_all || is_here;
        }
    }

    /// Names a variable for each passage that anything asked about.
    pub(super) fn name(&mut self, taken: &mut TakenNames) {
        for (title, counts) in &self.asked {
            let (verb, kind) = if *counts {
                ("visits", Kind::Count)
            } else {
                ("visited", Kind::Boolean)
            };
            let variable = taken.claim_like(&source_name(&format!("{verb}_{title}")));
            self.kinds.insert(variable.clone(), kind);
            let visited = Visited { variable, kind };
            self.variables.insert(title.clone(), visited);
        }
    }

    pub(super) fn kind(&self, variable: &str) -> Option<Kind> {
        self.kinds.get(variable).copied()
    }

    /// `parts` with a variable for each question about a visit.
    pub(super) fn replace<'a>(&self, title: &str, mut parts: Vec<Token<'a>>) -> Vec<Token<'a>> {
        for asked in find(title, &parts).into_iter().rev() {
            let Some(visited) = self.variables.get(&*asked.title) else {
                continue;
            };
            let variable = Token::Variable(visited.variable.clone().into());
            let is_here = asked.is_before && asked.title == title;
            let count = is_here.then_some([Token::Symbol(">"), Token::Number("1")]);
            let question = [variable].into_iter().chain(count.into_iter().flatten());
            parts.splice(asked.tokens, question.collect::<Vec<_>>());
        }
        parts
    }

    /// What remembers that the passage called `title` has started.
    pub(super) fn starting<'a>(&self, at: SourceLine<'a>, title: &str) -> Option<Statement<'a>> {
        let visited = self.variables.get(title)?;
        let assignment = match visited.kind {
            Kind::Count => Assignment::Change("1".to_owned()),
            _ => Assignment::Set(Literal::Boolean(true)),
        };
        let set = Ok((visited.variable.clone().into(), assignment));
        Some(Statement::on(at, StatementKind::Set(set)))
    }
}

/// Each question about a visit in `tokens`, in order.
fn find<'a>(title: &str, tokens: &[Token<'a>]) -> Vec<Asked<'a>> {
    let mut found = Vec::new();
    let mut start = 0;
    while start < tokens.len() {
        let here = || Cow::Owned(title.to_owned());
        let (len, passage, is_before) = match &tokens[start..] {
            [
                Token::Name("visited" | "hasVisited"),
                Token::Symbol("("),
                Token::Text(passage),
                Token::Symbol(")"),
                ..,
            ] => (4, passage.clone(), false),
            [
                Token::Name("visited"),
                Token::Symbol("("),
                Token::Symbol(")"),
                ..,
            ] => (3, here(), false),
            [
                Token::Symbol("("),
                Token::Name("history"),
                Token::Symbol(":"),
                Token::Symbol(")"),
                Token::Name("contains"),
                Token::Text(passage),
                ..,
            ] => (6, passage.clone(), true),
            [
                Token::Symbol("("),
                Token::Name("visited"),
                Token::Symbol(":"),
                Token::Text(passage),
                Token::Symbol(")"),
                ..,
            ] => (5, passage.clone(), true),
            [Token::Name("visits" | "visit"), after @ ..]
                if after.first() != Some(&Token::Symbol("(")) =>
            {
                (1, here(), false)
            }
            _ => {
                start += 1;
                continue;
            }
        };
        found.push(Asked {
            tokens: start..start + len,
            title: passage,
            is_before,
        });
        start += len;
    }
    found
}

/// Whether what's beside `token` has to be a number.
fn needs_count(token: &Token<'_>) -> bool {
    matches!(
        token,
        Token::Name("is" | "eq" | "neq" | "gt" | "gte" | "lt" | "lte" | "to")
            | Token::Symbol("==" | "!=" | "<" | ">" | "<=" | ">=" | "+" | "-" | "*" | "/" | "%")
    )
}
