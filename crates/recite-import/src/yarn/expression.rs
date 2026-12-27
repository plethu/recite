//! Yarn's expressions.
use std::borrow::Cow;

use super::YARN;
use super::scan::string_len;
use crate::script::expression::{self, Assignment, Expression, Literal, Token, first_literal};

pub(super) fn condition(source: &str) -> Result<Expression<'_>, String> {
    expression::condition(&YARN, &tokens(source)?)
}

/// The value of an expression that is only text, a number, or true or false.
pub(super) fn literal(source: &str) -> Option<Literal<'_>> {
    expression::literal(&tokens(source).ok()?)
}

/// The variable that a `<<set>>` changes, and what it does to it.
pub(super) fn assignment(source: &str) -> Result<(Cow<'_, str>, Assignment<'_>), String> {
    let assignment = tokens(source)
        .ok()
        .as_deref()
        .and_then(expression::assignment);
    assignment.ok_or_else(|| {
        format!(
            "Recite can only set a variable, add to it or subtract from it. Do `{source}` in your \
             game."
        )
    })
}

/// A declaration's variable and its first value.
pub(super) fn declaration(source: &str) -> Result<(Cow<'_, str>, Literal<'_>), String> {
    let declared = tokens(source).ok().as_deref().and_then(declared);
    declared.ok_or_else(|| {
        format!(
            "Recite can't convert `<<declare {source}>>`. Set it to a \
             number, text, `true` or `false`."
        )
    })
}

fn declared<'a>(tokens: &[Token<'a>]) -> Option<(Cow<'a, str>, Literal<'a>)> {
    let [
        Token::Variable(variable),
        Token::Symbol("=") | Token::Name("to"),
        value @ ..,
    ] = tokens
    else {
        return None;
    };
    match first_literal(value)? {
        (value, [] | [Token::Name("as"), ..]) => Some((variable.clone(), value)),
        _ => None,
    }
}

fn tokens(source: &str) -> Result<Vec<Token<'_>>, String> {
    const PAIRS: [&str; 8] = ["==", "!=", "&&", "||", "<=", ">=", "+=", "-="];
    let mut tokens = Vec::new();
    let mut rest = source.trim_start();
    while let Some(first) = rest.chars().next() {
        let word = |text: &str| {
            text.find(|character: char| !(character == '_' || character.is_alphanumeric()))
                .unwrap_or(text.len())
        };
        let (token, len) = if first == '"' {
            let len = string_len(rest);
            if len < 2 || !rest[..len].ends_with('"') {
                return Err("This text has no closing `\"`.".to_owned());
            }
            (Token::Text(rest[1..len - 1].into()), len)
        } else if first == '$' {
            let len = 1 + word(&rest[1..]);
            (Token::Variable(rest[1..len].into()), len)
        } else if first.is_ascii_digit() {
            let len = rest
                .find(|character: char| !(character == '.' || character.is_ascii_digit()))
                .unwrap_or(rest.len());
            (Token::Number(&rest[..len]), len)
        } else if first == '_' || first.is_alphabetic() {
            let len = word(rest);
            (Token::Name(&rest[..len]), len)
        } else {
            let len = PAIRS
                .iter()
                .find(|pair| rest.starts_with(**pair))
                .map_or(first.len_utf8(), |pair| pair.len());
            (Token::Symbol(&rest[..len]), len)
        };
        tokens.push(token);
        rest = rest[len..].trim_start();
    }
    Ok(tokens)
}
