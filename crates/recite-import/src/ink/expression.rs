//! Ink's expressions.
use std::borrow::Cow;

use super::INK;
use super::scan::{self, find, unescaped};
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
                return Err(format!(
                    "Recite can't fill in `\"{text}\"` here. Build this text in your game."
                ));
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
        self.named(&parts(source)?)
    }

    fn named(&self, parts: &[Token<'a>]) -> Result<Vec<Token<'a>>, String> {
        let mut tokens = Vec::with_capacity(parts.len());
        for (index, token) in parts.iter().enumerate() {
            match token {
                Token::Name(name) if !is_function(parts, index) => {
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
        let mut tokens = grouped(self.tokens(subject)?);
        tokens.push(Token::Symbol("=="));
        tokens.append(&mut grouped(self.tokens(value)?));
        self.asked(&tokens)
    }

    fn asked(&self, tokens: &[Token<'a>]) -> Result<Expression<'a>, String> {
        self.truth(expression::condition(&INK, &self.comparable(tokens))?)
    }

    /// `tokens` where each variable is compared with a value of its own kind. In Ink, true is 1
    /// and false is 0.
    fn comparable(&self, tokens: &[Token<'a>]) -> Vec<Token<'a>> {
        let mut comparable = tokens.to_vec();
        for (at, token) in tokens.iter().enumerate() {
            if at == 0 || !matches!(token, Token::Symbol("==" | "!=")) {
                continue;
            }
            // A `not` before the variable is part of what's compared.
            let is_negated =
                at > 1 && matches!(tokens[at - 2], Token::Name("not") | Token::Symbol("!"));
            let pairs = [(at - 1, at + 1), (at + 1, at - 1)];
            for (variable, value) in pairs.into_iter().skip(usize::from(is_negated)) {
                if let Some(Token::Variable(variable)) = tokens.get(variable)
                    && let Some(alike) = tokens
                        .get(value)
                        .and_then(|value| self.alike(variable, value))
                {
                    comparable[value] = alike;
                }
            }
        }
        comparable
    }

    /// `value` as the kind of value that `variable` has, if it's written as another.
    fn alike(&self, variable: &str, value: &Token<'a>) -> Option<Token<'a>> {
        Some(match (self.story.kind(variable)?, value) {
            (Kind::Number | Kind::Count, Token::Name("true")) => Token::Number("1"),
            (Kind::Number | Kind::Count, Token::Name("false")) => Token::Number("0"),
            (Kind::Boolean, Token::Number("1")) => Token::Name("true"),
            (Kind::Boolean, Token::Number("0")) => Token::Name("false"),
            _ => return None,
        })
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
                        "`{variable}` is text. Compare it with something, such as \
                         `{variable} != \"\"`."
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
    pub(super) fn logic(&self, source: &'a str) -> Vec<StatementKind<'a>> {
        self.called(source)
            .unwrap_or_else(|| vec![self.one_logic(source)])
    }

    /// What `source` does when it only calls a function that changes variables.
    fn called(&self, source: &'a str) -> Option<Vec<StatementKind<'a>>> {
        let call = parts(source).ok()?;
        let [
            Token::Name(function),
            Token::Symbol("("),
            args @ ..,
            Token::Symbol(")"),
        ] = call.as_slice()
        else {
            return None;
        };
        let (parameters, lines) = self.story.function(function)?;
        let args = args.split(|token| *token == Token::Symbol(","));
        let args = args.filter(|arg| !arg.is_empty()).collect::<Vec<_>>();
        if args.len() != parameters.len() {
            return None;
        }
        let elsewhere = Expressions {
            scope: Scope::default(),
            ..*self
        };
        let change = |line: &&'a str| {
            let mut tokens = Vec::new();
            for (index, token) in parts(line).ok()?.into_iter().enumerate() {
                let given = parameters.iter().zip(&args).find(
                    |(parameter, _)| matches!(token, Token::Name(name) if name == parameter.name),
                );
                match given {
                    // Only the function sees this change.
                    Some((parameter, _)) if index == 0 && !parameter.is_ref => return None,
                    Some((_, arg)) => tokens.append(&mut self.named(arg).ok()?),
                    None => tokens.append(&mut elsewhere.named(&[token]).ok()?),
                }
            }
            expression::assignment(&tokens).map(|change| StatementKind::Set(Ok(change)))
        };
        lines.iter().map(change).collect()
    }

    fn one_logic(&self, source: &'a str) -> StatementKind<'a> {
        let unsupported = |detail: &'static str| StatementKind::Unsupported {
            detail: detail.into(),
            ends: false,
        };
        match scan::name(source) {
            Some(("temp", _)) => {
                return unsupported("Recite has no temporary variables. Use a `VAR`.");
            }
            Some(("return", _)) => {
                return unsupported("Ink only allows `return` in a function. Use a jump here.");
            }
            _ => {}
        }
        let tokens = match self.tokens(source) {
            Ok(tokens) => tokens,
            Err(detail) => return StatementKind::Set(Err(detail)),
        };
        if let [Token::Name(function), Token::Symbol("("), ..] = tokens.as_slice() {
            return StatementKind::Effect(Effect {
                function: Cow::Borrowed(function),
                args: effect_args(function, &tokens),
            });
        }
        StatementKind::Set(expression::assignment(&tokens).ok_or_else(|| {
            format!(
                "Recite can only set a variable, add to it or subtract from it. Do `{source}` in \
                 your game."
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
            _ => Err(format!(
                "Recite can't convert `VAR {source}`. Set it to a number, text, `true` or `false`."
            )),
        }
    }
}

/// `tokens` as one side of a comparison.
fn grouped(mut tokens: Vec<Token<'_>>) -> Vec<Token<'_>> {
    if tokens.len() > 1 && expression::literal(&tokens).is_none() {
        tokens.insert(0, Token::Symbol("("));
        tokens.push(Token::Symbol(")"));
    }
    tokens
}

fn effect_args<'a>(function: &str, tokens: &[Token<'a>]) -> Result<Args<'a>, String> {
    if INK.functions.contains(&function) {
        return Err(format!(
            "Recite has no `{function}`. Use a function in your game instead."
        ));
    }
    match expression::condition(&INK, tokens)? {
        Expression::Call(call) => Ok(Args::Values(call.args)),
        _ => Err(format!(
            "Put only one function call here, such as `{function}()`."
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
