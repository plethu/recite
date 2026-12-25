//! The parts of Yarn's expressions.
use super::scan::string_len;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Token<'a> {
    Name(&'a str),
    Variable(&'a str),
    Text(&'a str),
    Number(&'a str),
    Symbol(&'a str),
}

pub(super) fn tokens(source: &str) -> Result<Vec<Token<'_>>, String> {
    const PAIRS: [&str; 7] = ["==", "!=", "&&", "||", "<=", ">=", "^"];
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
            (Token::Text(&rest[1..len - 1]), len)
        } else if first == '$' {
            let len = 1 + word(&rest[1..]);
            (Token::Variable(&rest[1..len]), len)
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
