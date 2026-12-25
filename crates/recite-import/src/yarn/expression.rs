//! Conditions in Yarn's expressions.
use super::MAX_NESTING;
use super::token::{Token, tokens};
use crate::VariableAccess as Access;

#[derive(Clone, Debug, PartialEq)]
pub(super) enum Expression<'a> {
    Call(Call<'a>),
    Not(Box<Self>),
    All(Vec<Self>),
    Any(Vec<Self>),
    /// A function's answer compared with text.
    Equals(Call<'a>, &'a str),
    Variable(Question<'a>),
}

/// What a condition asks about a variable.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Question<'a> {
    pub(super) variable: &'a str,
    pub(super) asks: Asks<'a>,
}

#[derive(Clone, Debug, PartialEq)]
pub(super) enum Asks<'a> {
    IsTrue,
    Compares(Access, Literal<'a>),
}

impl<'a> Expression<'a> {
    /// Calls `visitor` with this and each condition inside it.
    pub(super) fn visit(&self, visitor: &mut impl FnMut(&Self)) {
        visitor(self);
        match self {
            Self::Not(inner) => inner.visit(visitor),
            Self::All(parts) | Self::Any(parts) => {
                for part in parts {
                    part.visit(visitor);
                }
            }
            Self::Call(_) | Self::Equals(..) | Self::Variable(_) => {}
        }
    }

    const fn is_true(variable: &'a str) -> Self {
        Self::Variable(Question {
            variable,
            asks: Asks::IsTrue,
        })
    }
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

enum Operand<'a> {
    Expression(Expression<'a>),
    Variable(&'a str),
    Literal(Literal<'a>),
}

impl<'a> Operand<'a> {
    fn into_condition(self) -> Result<Expression<'a>, String> {
        match self {
            Self::Expression(expression) => Ok(expression),
            Self::Variable(variable) => Ok(Expression::is_true(variable)),
            Self::Literal(_) => Err(NOT_A_FUNCTION.to_owned()),
        }
    }
}

#[derive(Clone, Copy)]
enum Order {
    Over,
    AtLeast,
    Under,
    AtMost,
}

impl Order {
    const fn access(self) -> Access {
        match self {
            Self::Over => Access::Over,
            Self::AtLeast => Access::AtLeast,
            Self::Under => Access::Under,
            Self::AtMost => Access::AtMost,
        }
    }

    /// The same comparison with its sides swapped.
    const fn reversed(self) -> Self {
        match self {
            Self::Over => Self::Under,
            Self::AtLeast => Self::AtMost,
            Self::Under => Self::Over,
            Self::AtMost => Self::AtLeast,
        }
    }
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

/// How much `source` adds to `variable`, when that's all it does.
pub(super) fn change(variable: &str, source: &str) -> Option<String> {
    match tokens(source).ok()?.as_slice() {
        [
            Token::Variable(name),
            Token::Symbol("+"),
            Token::Number(amount),
        ]
        | [
            Token::Number(amount),
            Token::Symbol("+"),
            Token::Variable(name),
        ] if *name == variable => Some((*amount).to_owned()),
        [
            Token::Variable(name),
            Token::Symbol("-"),
            Token::Number(amount),
        ] if *name == variable => Some(format!("-{amount}")),
        _ => None,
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
        if let Some(order) = self.order() {
            let (variable, access, value) = match (left, self.operand()?) {
                (Operand::Variable(variable), Operand::Literal(value)) => {
                    (variable, order.access(), value)
                }
                (Operand::Literal(value), Operand::Variable(variable)) => {
                    (variable, order.reversed().access(), value)
                }
                _ => return Err(NOT_A_VALUE.to_owned()),
            };
            return match value {
                Literal::Number(_) => Ok(Expression::Variable(Question {
                    variable,
                    asks: Asks::Compares(access, value),
                })),
                Literal::Text(_) | Literal::Boolean(_) => Err(NOT_A_VALUE.to_owned()),
            };
        }
        let is_equal = if self.take(&["==", "is", "eq"]) {
            true
        } else if self.take(&["!=", "neq"]) {
            false
        } else {
            return left.into_condition();
        };
        let right = self.operand()?;
        match (left, right) {
            (Operand::Variable(variable), Operand::Literal(value))
            | (Operand::Literal(value), Operand::Variable(variable)) => {
                let (expression, is_asked) = match value {
                    Literal::Boolean(value) => (Expression::is_true(variable), value),
                    value => {
                        let asks = Asks::Compares(Access::Is, value);
                        (Expression::Variable(Question { variable, asks }), true)
                    }
                };
                Ok(if is_asked == is_equal {
                    expression
                } else {
                    Expression::Not(expression.into())
                })
            }
            (Operand::Variable(_), _) | (_, Operand::Variable(_)) => Err(NOT_A_VALUE.to_owned()),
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

    fn order(&mut self) -> Option<Order> {
        const ORDERS: [(&[&str], Order); 4] = [
            (&[">", "gt"], Order::Over),
            (&[">=", "gte"], Order::AtLeast),
            (&["<", "lt"], Order::Under),
            (&["<=", "lte"], Order::AtMost),
        ];
        ORDERS
            .into_iter()
            .find_map(|(spellings, order)| self.take(spellings).then_some(order))
    }

    fn operand(&mut self) -> Result<Operand<'a>, String> {
        if self.take(&["not", "!"]) {
            self.nest()?;
            let expression = self.operand()?.into_condition()?;
            return Ok(Operand::Expression(Expression::Not(expression.into())));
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
            Some(Token::Variable(variable)) => Ok(Operand::Variable(variable)),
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

const NOT_A_VALUE: &str =
    "Recite can only compare a variable with a value, such as `$gold > 3`. Use a function instead.";

fn unexpected(token: Token<'_>) -> String {
    match token {
        Token::Variable(name) => format!(
            "A function in Recite can't be given a variable. Your game can look up `${name}`."
        ),
        Token::Name(text) | Token::Number(text) | Token::Symbol(text) => {
            format!("A condition in Recite can't have `{text}` here.")
        }
        Token::Text(text) => format!("A condition in Recite can't have `\"{text}\"` here."),
    }
}
