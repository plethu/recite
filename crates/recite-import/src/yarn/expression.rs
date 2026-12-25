//! Conditions in Yarn's expressions.
use super::MAX_NESTING;
use super::scan::string_len;

#[derive(Clone, Debug, PartialEq)]
pub(super) enum Expression<'a> {
    Call(Call<'a>),
    Not(Box<Self>),
    All(Vec<Self>),
    Any(Vec<Self>),
    /// A function's answer compared with text.
    Equals(Call<'a>, &'a str),
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Call<'a> {
    pub(super) function: &'a str,
    pub(super) args: Vec<Literal<'a>>,
}

#[derive(Clone, Debug, PartialEq)]
pub(super) enum Literal<'a> {
    Text(&'a str),
    Number(String),
    Boolean(bool),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Token<'a> {
    Name(&'a str),
    Variable(&'a str),
    Text(&'a str),
    Number(&'a str),
    Symbol(&'a str),
}

enum Operand<'a> {
    Expression(Expression<'a>),
    Literal(Literal<'a>),
}

pub(super) fn parse(source: &str) -> Result<Expression<'_>, String> {
    let mut parser = Parser {
        tokens: tokens(source)?,
        at: 0,
        levels: 0,
    };
    let expression = parser.condition()?;
    match parser.tokens.get(parser.at) {
        None => Ok(expression),
        Some(token) => Err(unexpected(*token)),
    }
}

/// The value of an expression that is only text, a number, or true or false.
pub(super) fn literal(source: &str) -> Option<Literal<'_>> {
    let mut parser = Parser {
        tokens: tokens(source).ok()?,
        at: 0,
        levels: 0,
    };
    let literal = parser.literal()?;
    (parser.at == parser.tokens.len()).then_some(literal)
}

struct Parser<'a> {
    tokens: Vec<Token<'a>>,
    at: usize,
    /// How many conditions are inside another, at most.
    levels: usize,
}

impl<'a> Parser<'a> {
    fn next(&mut self) -> Option<Token<'a>> {
        let token = self.tokens.get(self.at).copied();
        self.at += usize::from(token.is_some());
        token
    }

    fn take(&mut self, spellings: &[&str]) -> bool {
        let found = match self.tokens.get(self.at) {
            Some(Token::Name(word) | Token::Symbol(word)) => spellings.contains(word),
            _ => false,
        };
        self.at += usize::from(found);
        found
    }

    fn nest(&mut self) -> Result<(), String> {
        self.levels += 1;
        if self.levels > MAX_NESTING {
            return Err("This condition has too many parts for Recite.".to_owned());
        }
        Ok(())
    }

    /// Yarn gives `and` and `or` the same precedence, and reads them from the left.
    fn condition(&mut self) -> Result<Expression<'a>, String> {
        let mut left = self.comparison()?;
        loop {
            if self.take(&["and", "&&"]) {
                let right = self.comparison()?;
                left = match left {
                    Expression::All(mut all) => {
                        all.push(right);
                        Expression::All(all)
                    }
                    left => {
                        self.nest()?;
                        Expression::All(vec![left, right])
                    }
                };
            } else if self.take(&["or", "||"]) {
                let right = self.comparison()?;
                left = match left {
                    Expression::Any(mut any) => {
                        any.push(right);
                        Expression::Any(any)
                    }
                    left => {
                        self.nest()?;
                        Expression::Any(vec![left, right])
                    }
                };
            } else {
                return Ok(left);
            }
        }
    }

    fn comparison(&mut self) -> Result<Expression<'a>, String> {
        let left = self.operand()?;
        let is_equal = if self.take(&["==", "is", "eq"]) {
            true
        } else if self.take(&["!=", "neq"]) {
            false
        } else {
            return match left {
                Operand::Expression(expression) => Ok(expression),
                Operand::Literal(_) => Err(NOT_A_FUNCTION.to_owned()),
            };
        };
        let right = self.operand()?;
        match (left, right) {
            (Operand::Expression(expression), Operand::Literal(Literal::Boolean(value)))
            | (Operand::Literal(Literal::Boolean(value)), Operand::Expression(expression)) => {
                Ok(if value == is_equal {
                    expression
                } else {
                    Expression::Not(expression.into())
                })
            }
            (
                Operand::Expression(Expression::Call(call)),
                Operand::Literal(Literal::Text(value)),
            )
            | (
                Operand::Literal(Literal::Text(value)),
                Operand::Expression(Expression::Call(call)),
            ) if is_equal => Ok(Expression::Equals(call, value)),
            _ => Err(NOT_A_FUNCTION.to_owned()),
        }
    }

    fn operand(&mut self) -> Result<Operand<'a>, String> {
        if self.take(&["not", "!"]) {
            self.nest()?;
            return match self.operand()? {
                Operand::Expression(expression) => {
                    Ok(Operand::Expression(Expression::Not(expression.into())))
                }
                Operand::Literal(_) => Err(NOT_A_FUNCTION.to_owned()),
            };
        }
        if self.take(&["("]) {
            self.nest()?;
            let expression = self.condition()?;
            return if self.take(&[")"]) {
                Ok(Operand::Expression(expression))
            } else {
                Err("This condition has no `)`.".to_owned())
            };
        }
        if let Some(literal) = self.literal() {
            return Ok(Operand::Literal(literal));
        }
        match self.next() {
            Some(Token::Name(function)) if self.take(&["("]) => {
                let args = self.args()?;
                Ok(Operand::Expression(Expression::Call(Call {
                    function,
                    args,
                })))
            }
            Some(token) => Err(unexpected(token)),
            None => Err("This condition is unfinished.".to_owned()),
        }
    }

    fn args(&mut self) -> Result<Vec<Literal<'a>>, String> {
        let mut args = Vec::new();
        while !self.take(&[")"]) {
            if !args.is_empty() && !self.take(&[","]) {
                return Err("This function has no `)`.".to_owned());
            }
            match self.literal() {
                Some(literal) => args.push(literal),
                None => {
                    return Err(self
                        .next()
                        .map_or_else(|| "This function has no `)`.".to_owned(), unexpected));
                }
            }
        }
        Ok(args)
    }

    fn literal(&mut self) -> Option<Literal<'a>> {
        let start = self.at;
        let sign = if self.take(&["-"]) { "-" } else { "" };
        let literal = match self.next() {
            Some(Token::Number(number)) => Some(Literal::Number(format!("{sign}{number}"))),
            Some(Token::Text(text)) if sign.is_empty() => Some(Literal::Text(text)),
            Some(Token::Name("true")) if sign.is_empty() => Some(Literal::Boolean(true)),
            Some(Token::Name("false")) if sign.is_empty() => Some(Literal::Boolean(false)),
            _ => None,
        };
        if literal.is_none() {
            self.at = start;
        }
        literal
    }
}

const NOT_A_FUNCTION: &str =
    "A condition in Recite asks your game a question. Use a function that answers yes or no.";

fn unexpected(token: Token<'_>) -> String {
    match token {
        Token::Variable(name) => format!(
            "A condition in Recite can't use a variable. Replace `${name}` with a function."
        ),
        Token::Name(text) | Token::Number(text) | Token::Symbol(text) => {
            format!("A condition in Recite can't have `{text}` here.")
        }
        Token::Text(text) => format!("A condition in Recite can't have `\"{text}\"` here."),
    }
}

fn tokens(source: &str) -> Result<Vec<Token<'_>>, String> {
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
