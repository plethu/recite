//! SugarCube and Harlowe expression tokens, before resolving story variables and visits.
use std::borrow::Cow;

use super::scan::{name_len, quoted, unescaped};
use crate::script::expression::Token;

/// The parts of `source`, with each name as it's written.
pub(super) fn tokens(source: &str) -> Result<Vec<Token<'_>>, String> {
    const SYMBOLS: [(&str, &str); 12] = [
        ("===", "=="),
        ("!==", "!="),
        ("==", "=="),
        ("!=", "!="),
        ("&&", "&&"),
        ("||", "||"),
        ("<=", "<="),
        (">=", ">="),
        ("+=", "+="),
        ("-=", "-="),
        ("++", "++"),
        ("--", "--"),
    ];
    let mut tokens = Vec::new();
    let mut rest = source.trim_start();
    while let Some(first) = rest.chars().next() {
        let (token, len) = if matches!(first, '"' | '\'') {
            let Some((text, after)) = quoted(rest) else {
                return Err(format!("This text has no closing `{first}`."));
            };
            (Token::Text(unescaped(text)), rest.len() - after.len())
        } else if first == '$' {
            let Some((name, len)) = variable(rest)? else {
                return Err("This `$` has no name after it.".to_owned());
            };
            (Token::Variable(name), len)
        } else if first == '_' {
            let len = rest.find(char::is_whitespace).unwrap_or(rest.len());
            return Err(format!(
                "Recite has no temporary variables. Start the name of `{}` with `$` instead.",
                &rest[..len]
            ));
        } else if first.is_ascii_digit() {
            let is_number = |character: char| character == '.' || character.is_ascii_digit();
            let len = rest.find(|character| !is_number(character));
            let len = len.unwrap_or(rest.len());
            (Token::Number(&rest[..len]), len)
        } else if let Some(len) = path_len(rest) {
            (Token::Name(&rest[..len]), len)
        } else if let Some((written, symbol)) = SYMBOLS
            .iter()
            .find(|(written, _)| rest.starts_with(written))
        {
            (Token::Symbol(symbol), written.len())
        } else {
            let len = first.len_utf8();
            (Token::Symbol(&rest[..len]), len)
        };
        rest = rest[len..].trim_start();
        // `is not` is one comparison.
        if token == Token::Name("isnot") || token == Token::Name("is") && is_not(rest) {
            rest = rest.trim_prefix("not").trim_start();
            tokens.push(Token::Symbol("!="));
        } else {
            tokens.push(token);
        }
    }
    Ok(tokens)
}

fn is_not(rest: &str) -> bool {
    rest.strip_prefix("not")
        .is_some_and(|rest| rest.starts_with(char::is_whitespace))
}

/// How long the name at the start of `text` is, with the objects that it's in.
fn path_len(text: &str) -> Option<usize> {
    let mut len = name_len(text)?;
    while let Some(property) = text[len..].strip_prefix('.')
        && let Some(property_len) = name_len(property)
    {
        len += 1 + property_len;
    }
    Some(len)
}

/// The variable at the start of `text`, named after its properties too, and how long it is.
fn variable(text: &str) -> Result<Option<(Cow<'_, str>, usize)>, String> {
    let Some(len) = name_len(&text[1..]) else {
        return Ok(None);
    };
    let mut end = 1 + len;
    let mut name = Cow::Borrowed(&text[1..end]);
    loop {
        let rest = &text[end..];
        let Some(property) = rest.strip_prefix('.').or_else(|| rest.strip_prefix("'s ")) else {
            break;
        };
        let start = end + rest.len() - property.len();
        let len = name_len(property).filter(|len| {
            let is_call = property[*len..].starts_with('(');
            property[..*len] != *"length" && !is_call
        });
        let Some(len) = len else {
            return Err(inside(&text[..end]));
        };
        name = format!("{name}.{}", &property[..len]).into();
        end = start + len;
    }
    if text[end..].starts_with('[') {
        return Err(inside(&text[..end]));
    }
    Ok(Some((name, end)))
}

fn inside(variable: &str) -> String {
    format!(
        "Recite can't read or change what's inside `{variable}`. Do this in your game, with a \
         condition such as `has_item(\"lantern\")` or an effect such as `give(\"lantern\")`."
    )
}
