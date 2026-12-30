//! A command as a call to the game.
use std::borrow::Cow;

use super::expression::{remedy, tokens};
use super::scan::expression_len;
use super::units::braced;
use crate::guidance::Advice;
use crate::script::expression::{Literal, literal};
use crate::script::syntax::{Args, Effect, Word};

/// `source` is a command's name and its arguments.
pub(super) fn effect(source: &str) -> Effect<'_> {
    let name = source.split_whitespace().next().unwrap_or_default();
    match words(source) {
        Ok(mut words) if !words.is_empty() => Effect {
            function: Cow::Owned(words.remove(0).text),
            args: Ok(Args::Words(words)),
        },
        Ok(_) => Effect {
            function: Cow::Borrowed(name),
            args: Ok(Args::Words(Vec::new())),
        },
        Err(problem) => Effect {
            function: Cow::Borrowed(name),
            args: Err(problem),
        },
    }
}

/// Splits a command at its spaces, outside quotes.
fn words(source: &str) -> Result<Vec<Word>, Advice> {
    let mut words = Vec::new();
    let mut word: Option<Word> = None;
    let mut in_quotes = false;
    let mut rest = source;
    while let Some(character) = rest.chars().next() {
        let mut len = character.len_utf8();
        if character.is_whitespace() && !in_quotes {
            words.extend(word.take());
        } else {
            let word = word.get_or_insert(Word {
                text: String::new(),
                is_quoted: false,
            });
            match character {
                '"' => {
                    in_quotes.toggle();
                    word.is_quoted = true;
                }
                '\\' if in_quotes && rest[1..].starts_with(['"', '\\']) => {
                    word.text.push_str(&rest[1..2]);
                    len = 2;
                }
                '{' => {
                    len = expression_len(rest);
                    let expression = braced(&rest[..len])?;
                    let tokens = tokens(expression).unwrap_or_default();
                    match literal(&tokens) {
                        Some(Literal::Text(text))
                            if !in_quotes && text.contains(char::is_whitespace) =>
                        {
                            return Err(format!(
                                "Put quotes around `{{{expression}}}`. Without them, it can be \
                                 split into several arguments."
                            )
                            .into());
                        }
                        Some(Literal::Text(text)) => word.text.push_str(&text),
                        Some(Literal::Number(number)) => word.text.push_str(&number),
                        Some(Literal::Boolean(value)) => word.text.push_str(&value.to_string()),
                        None => {
                            return Err(Advice::with(
                                format!(
                                    "An effect in Recite can't use `{expression}`. Your game can look \
                                     it up."
                                ),
                                remedy(&tokens),
                            ));
                        }
                    }
                }
                _ => word.text.push(character),
            }
        }
        rest = &rest[len..];
    }
    words.extend(word);
    Ok(words)
}
