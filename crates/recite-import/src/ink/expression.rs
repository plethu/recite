//! Ink's expressions.
use std::borrow::Cow;

use super::INK;
use super::scan::{find, unescaped};
use super::story::{Kind, Scope, Story};
use crate::VariableAccess as Access;
use crate::script::expression::{self, Asks, Assignment, Expression, Literal, Question, Token};
use crate::script::syntax::{Args, Effect, StatementKind};

/// The parts of `source`, with each name as it's written.
pub(super) fn parts(source: &str) -> Result<Vec<Token<'_>>, String> {
    const PAIRS: [&str; 12] = [
        "==", "!=", "&&", "||", "<=", ">=", "+=", "-=", "++", "--", "!?", "->",
    ];
    let mut tokens = Vec::new();
    let mut rest = source.trim_start();
    while let Some(first) = rest.chars().next() {
        let (token, len) = if first == '"' {
            let inner = &rest[1..];
            let len = find(inner, |rest| rest.starts_with('"'));
            if len == inner.len() {
                return Err("This text has no closing `\"`.".to_owned());
            }
            let text = &inner[..len];
            if find(text, |rest| rest.starts_with('{')) < text.len() {
                return Err(format!("Recite can't work out `\"{text}\"`."));
            }
            (Token::Text(unescaped(text).into()), len + 2)
        } else if first.is_ascii_digit() {
            let len = rest
                .find(|character: char| !(character == '.' || character.is_ascii_digit()))
                .unwrap_or(rest.len());
            (Token::Number(&rest[..len]), len)
        } else if first == '_' || first.is_alphabetic() {
            let is_path = |character: char| {
                character == '_' || character == '.' || character.is_alphanumeric()
            };
            let len = rest
                .find(|character| !is_path(character))
                .unwrap_or(rest.len());
            (Token::Name(&rest[..len]), len)
        } else {
            let pair = PAIRS.iter().find(|pair| rest.starts_with(**pair));
            let len = pair.map_or(first.len_utf8(), |pair| pair.len());
            (Token::Symbol(&rest[..len]), len)
        };
        tokens.push(token);
        rest = rest[len..].trim_start();
    }
    Ok(tokens)
}

/// Whether the name at `index` is a function's.
pub(super) fn is_function(tokens: &[Token<'_>], index: usize) -> bool {
    tokens.get(index + 1) == Some(&Token::Symbol("("))
}

/// Expressions in one knot or stitch.
#[derive(Clone, Copy)]
pub(super) struct Expressions<'s, 'a> {
    pub(super) story: &'s Story<'a>,
    pub(super) scope: Scope<'a>,
}

impl<'a> Expressions<'_, 'a> {
    /// The parts of `source`, with variables and constants told apart from other names.
    pub(super) fn tokens(&self, source: &'a str) -> Result<Vec<Token<'a>>, String> {
        let parts = parts(source)?;
        let mut tokens = Vec::with_capacity(parts.len());
        for (index, token) in parts.iter().enumerate() {
            match token {
                Token::Name(name) if !is_function(&parts, index) => {
                    tokens.extend(self.story.named(self.scope, name)?);
                }
                token => tokens.push(token.clone()),
            }
        }
        Ok(tokens)
    }

    pub(super) fn condition(&self, source: &'a str) -> Result<Expression<'a>, String> {
        self.asked(&self.tokens(source)?)
    }

    /// Whether `subject` is `value`.
    pub(super) fn case(&self, subject: &'a str, value: &'a str) -> Result<Expression<'a>, String> {
        let mut tokens = self.tokens(subject)?;
        tokens.push(Token::Symbol("=="));
        tokens.extend(self.tokens(value)?);
        self.asked(&tokens)
    }

    fn asked(&self, tokens: &[Token<'a>]) -> Result<Expression<'a>, String> {
        self.truth(expression::condition(&INK, tokens)?)
    }

    /// `expression` where a number is true unless it's 0, as it is in Ink.
    fn truth(&self, expression: Expression<'a>) -> Result<Expression<'a>, String> {
        let all = |expressions: Vec<Expression<'a>>| -> Result<Vec<_>, String> {
            let expressions = expressions.into_iter();
            expressions
                .map(|expression| self.truth(expression))
                .collect()
        };
        Ok(match expression {
            Expression::Not(inner) => not(self.truth(*inner)?),
            Expression::All(expressions) => Expression::All(all(expressions)?),
            Expression::Any(expressions) => Expression::Any(all(expressions)?),
            Expression::Variable(Question {
                variable,
                asks: Asks::IsTrue,
            }) => match self.story.kind(&variable) {
                Some(Kind::Number) => not(compared(variable, Access::Is)),
                Some(Kind::Count) => compared(variable, Access::Over),
                Some(Kind::Text) => {
                    return Err(format!(
                        "`{variable}` is text, so Recite can't ask whether it's true."
                    ));
                }
                Some(Kind::Boolean) | None => Expression::Variable(Question {
                    variable,
                    asks: Asks::IsTrue,
                }),
            },
            expression => expression,
        })
    }

    /// What a line after a `~` does.
    pub(super) fn logic(&self, source: &'a str) -> StatementKind<'a> {
        let unsupported = |detail: &'static str| StatementKind::Unsupported {
            detail: detail.into(),
            ends: false,
        };
        let tokens = match self.tokens(source) {
            Ok(tokens) => tokens,
            Err(detail) => return StatementKind::Set(Err(detail)),
        };
        match tokens.as_slice() {
            [Token::Name("temp"), ..] => {
                return unsupported("Recite has no temporary variables. Use a `VAR`.");
            }
            [Token::Name("return"), ..] => {
                return unsupported("Recite has nothing for this to return to.");
            }
            [Token::Name(function), Token::Symbol("("), ..] => {
                return StatementKind::Effect(Effect {
                    function: Cow::Borrowed(function),
                    args: effect_args(function, &tokens),
                });
            }
            _ => {}
        }
        StatementKind::Set(expression::assignment(&tokens).ok_or_else(|| {
            format!(
                "Recite can't work out `{source}`. It can give a variable a value, add to it or \
                 take away from it."
            )
        }))
    }

    /// The variable that a `VAR` declares, and its first value.
    pub(super) fn declaration(
        &self,
        source: &'a str,
    ) -> Result<(Cow<'a, str>, Literal<'a>), String> {
        let tokens = self.tokens(source).unwrap_or_default();
        match expression::assignment(&tokens) {
            Some((variable, Assignment::Set(value))) => Ok((variable, value)),
            _ => Err(format!("`VAR {source}` is left out.")),
        }
    }
}

fn effect_args<'a>(function: &str, tokens: &[Token<'a>]) -> Result<Args<'a>, String> {
    if INK.functions.contains(&function) {
        return Err(format!(
            "`{function}` is built into Ink. Use a function of your game's."
        ));
    }
    match expression::condition(&INK, tokens)? {
        Expression::Call(call) => Ok(Args::Values(call.args)),
        _ => Err(format!(
            "Recite can only ask your game to do one thing here, such as `{function}()`."
        )),
    }
}

fn compared<'a>(variable: Cow<'a, str>, access: Access) -> Expression<'a> {
    Expression::Variable(Question {
        variable,
        asks: Asks::Compares(access, Literal::Number("0".to_owned())),
    })
}

pub(super) fn not(expression: Expression<'_>) -> Expression<'_> {
    match expression {
        Expression::Not(inner) => *inner,
        expression => Expression::Not(expression.into()),
    }
}
