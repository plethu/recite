//! Text, numbers, and true or false.
use std::borrow::Cow;

use super::Token;

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Literal<'a> {
    Text(Cow<'a, str>),
    Number(String),
    Boolean(bool),
}

/// The value of `tokens` that are only text, a number, or true or false.
pub(crate) fn literal<'a>(tokens: &[Token<'a>]) -> Option<Literal<'a>> {
    let (literal, rest) = first_literal(tokens)?;
    rest.is_empty().then_some(literal)
}

/// The value at the start of `tokens`, and what follows it.
pub(crate) fn first_literal<'t, 'a>(
    tokens: &'t [Token<'a>],
) -> Option<(Literal<'a>, &'t [Token<'a>])> {
    let literal = match tokens {
        [Token::Symbol("-"), Token::Number(number), ..] => Literal::Number(format!("-{number}")),
        [Token::Number(number), ..] => Literal::Number((*number).to_owned()),
        [Token::Text(text), ..] => Literal::Text(text.clone()),
        [Token::Name("true"), ..] => Literal::Boolean(true),
        [Token::Name("false"), ..] => Literal::Boolean(false),
        _ => return None,
    };
    let len = if matches!(tokens[0], Token::Symbol(_)) {
        2
    } else {
        1
    };
    Some((literal, &tokens[len..]))
}
