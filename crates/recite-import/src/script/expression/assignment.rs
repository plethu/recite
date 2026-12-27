//! What a script gives a variable.
use std::borrow::Cow;

use super::{Literal, Token, literal};

pub(crate) enum Assignment<'a> {
    Set(Literal<'a>),
    /// Adds a number, which can be negative.
    Change(String),
}

/// How much `tokens` add to `variable`, when that's all they do.
fn change(variable: &str, tokens: &[Token<'_>]) -> Option<String> {
    match tokens {
        [
            Token::Variable(name),
            Token::Symbol("+"),
            Token::Number(amount),
        ]
        | [
            Token::Number(amount),
            Token::Symbol("+"),
            Token::Variable(name),
        ] if name == variable => Some((*amount).to_owned()),
        [
            Token::Variable(name),
            Token::Symbol("-"),
            Token::Number(amount),
        ] if name == variable => Some(format!("-{amount}")),
        _ => None,
    }
}

/// The variable that `tokens` change, and what they do to it.
pub(crate) fn assignment<'a>(tokens: &[Token<'a>]) -> Option<(Cow<'a, str>, Assignment<'a>)> {
    let [Token::Variable(variable), operator, value @ ..] = tokens else {
        return None;
    };
    let amount = || match literal(value) {
        Some(Literal::Number(number)) => Some(number),
        _ => None,
    };
    let assignment = match operator {
        Token::Symbol("+=") => Assignment::Change(amount()?),
        Token::Symbol("++") if value.is_empty() => Assignment::Change("1".to_owned()),
        Token::Symbol("--") if value.is_empty() => Assignment::Change("-1".to_owned()),
        Token::Symbol("-=") => Assignment::Change(negative(&amount()?)),
        Token::Symbol("=") | Token::Name("to") => match literal(value) {
            Some(value) => Assignment::Set(value),
            None => Assignment::Change(change(variable, value)?),
        },
        _ => return None,
    };
    Some((variable.clone(), assignment))
}

fn negative(number: &str) -> String {
    number
        .strip_prefix('-')
        .map_or_else(|| format!("-{number}"), str::to_owned)
}
