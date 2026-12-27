//! Conditions, values and changes to variables, once a tool's own spelling is read.
use std::borrow::Cow;

use super::Tool;
use super::syntax::MAX_NESTING;
use crate::VariableAccess as Access;

/// The parts of an expression.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum Token<'a> {
    Name(&'a str),
    Variable(Cow<'a, str>),
    Text(Cow<'a, str>),
    Number(&'a str),
    Symbol(&'a str),
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Expression<'a> {
    Call(Call<'a>),
    Not(Box<Self>),
    All(Vec<Self>),
    Any(Vec<Self>),
    /// A function's answer compared with text.
    Equals(Call<'a>, Cow<'a, str>),
    Variable(Question<'a>),
}

/// What a condition asks about a variable.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Question<'a> {
    pub(crate) variable: Cow<'a, str>,
    pub(crate) asks: Asks<'a>,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Asks<'a> {
    IsTrue,
    Compares(Access, Literal<'a>),
}

impl<'a> Expression<'a> {
    /// Calls `visitor` with this and each condition inside it.
    pub(crate) fn visit(&self, visitor: &mut impl FnMut(&Self)) {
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

    const fn is_true(variable: Cow<'a, str>) -> Self {
        Self::Variable(Question {
            variable,
            asks: Asks::IsTrue,
        })
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Call<'a> {
    pub(crate) function: &'a str,
    pub(crate) args: Vec<Literal<'a>>,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Literal<'a> {
    Text(Cow<'a, str>),
    Number(String),
    Boolean(bool),
}

enum Operand<'a> {
    Expression(Expression<'a>),
    Variable(Cow<'a, str>),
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

pub(crate) enum Assignment<'a> {
    Set(Literal<'a>),
    /// Adds a number, which can be negative.
    Change(String),
}

pub(crate) fn condition<'a>(tool: &Tool, tokens: &[Token<'a>]) -> Result<Expression<'a>, String> {
    let mut parser = Parser::new(tool, tokens);
    let expression = parser.condition()?;
    match tokens.get(parser.at) {
        None => Ok(expression),
        Some(token) => Err(parser.unexpected(token)),
    }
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

struct Parser<'t, 'a> {
    tool: &'t Tool,
    tokens: &'t [Token<'a>],
    at: usize,
    /// How many conditions are inside another, at most.
    levels: usize,
}

impl<'t, 'a> Parser<'t, 'a> {
    const fn new(tool: &'t Tool, tokens: &'t [Token<'a>]) -> Self {
        Self {
            tool,
            tokens,
            at: 0,
            levels: 0,
        }
    }

    fn next(&mut self) -> Option<Token<'a>> {
        let token = self.tokens.get(self.at).cloned();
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

    /// Yarn and Ink give `and` and `or` the same precedence, and read them from the left.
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
                _ => return Err(self.not_a_value()),
            };
            return match value {
                Literal::Number(_) => Ok(Expression::Variable(Question {
                    variable,
                    asks: Asks::Compares(access, value),
                })),
                Literal::Text(_) | Literal::Boolean(_) => Err(self.not_a_value()),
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
            (Operand::Variable(_), _) | (_, Operand::Variable(_)) => Err(self.not_a_value()),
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
            Some(token) => Err(self.unexpected(&token)),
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
                    return Err(match self.next() {
                        Some(token) => self.unexpected(&token),
                        None => "This function has no `)`.".to_owned(),
                    });
                }
            }
        }
        Ok(args)
    }

    fn literal(&mut self) -> Option<Literal<'a>> {
        let (literal, rest) = first_literal(&self.tokens[self.at..])?;
        self.at = self.tokens.len() - rest.len();
        Some(literal)
    }

    fn not_a_value(&self) -> String {
        format!(
            "Recite can only compare a variable with a value, such as `{}gold > 3`. Use a \
             function instead.",
            self.tool.sigil
        )
    }

    fn unexpected(&self, token: &Token<'_>) -> String {
        match token {
            Token::Variable(name) => format!(
                "A function in Recite can't be given a variable. Your game can look up {}.",
                self.tool.variable(name)
            ),
            Token::Name(text) | Token::Number(text) | Token::Symbol(text) => {
                format!("A condition in Recite can't have `{text}` here.")
            }
            Token::Text(text) => format!("A condition in Recite can't have `\"{text}\"` here."),
        }
    }
}

const NOT_A_FUNCTION: &str =
    "A condition in Recite asks your game a question. Use a function that answers yes or no.";
