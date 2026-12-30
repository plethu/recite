mod lexer;
mod parser;
mod token;

use recite_core::{
    SourceSpan,
    ast::{ConditionCall, ConditionExpression},
    lexical::NameProblem,
};
use std::fmt;

use self::lexer::{LexContext, Lexer};
use self::parser::Parser;

// This bounds source syntax and the AST produced by recursive descent. It is
// separate from runtime evaluation depth: parentheses remain in the source AST
// but disappear during compilation, and wide boolean groups stay shallow.
pub(crate) const MAX_CONDITION_SYNTAX_NESTING: u8 = 128;

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct ParseError {
    pub(crate) span: SourceSpan,
    pub(crate) kind: ParseErrorKind,
}

impl ParseError {
    pub(super) const fn new(span: SourceSpan, kind: ParseErrorKind) -> Self {
        Self { span, kind }
    }

    pub(crate) fn compatibility_message(&self) -> String {
        self.kind.to_string()
    }
}

/// Stable parser error selectors. The parser keeps these structured until the
/// diagnostic presentation builder chooses typed localisable arguments.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum ParseErrorKind {
    UnexpectedCharacter(char),
    InvalidName { name: String, problem: NameProblem },
    UnterminatedString,
    InvalidFloat,
    InvalidInteger,
    ExpectedFunctionCall,
    ExpectedFunctionNameParen,
    ExpectedRightParen,
    ExpectedScalarArgument,
    PositionalAfterNamed,
    UnexpectedTrailingTokens,
    NestingLimitExceeded,
}

impl fmt::Display for ParseErrorKind {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnexpectedCharacter(character) => {
                write!(formatter, "unexpected character {character:?}")
            }
            Self::InvalidName { .. } => formatter.write_str("invalid name"),
            Self::UnterminatedString => formatter.write_str("unterminated string literal"),
            Self::InvalidFloat => formatter.write_str("invalid float literal"),
            Self::InvalidInteger => formatter.write_str("invalid integer literal"),
            Self::ExpectedFunctionCall => formatter.write_str("expected function call"),
            Self::ExpectedFunctionNameParen => {
                formatter.write_str("expected '(' after function name")
            }
            Self::ExpectedRightParen => formatter.write_str("expected ')'"),
            Self::ExpectedScalarArgument => formatter.write_str("expected scalar argument"),
            Self::PositionalAfterNamed => {
                formatter.write_str("unnamed arguments must come before named ones")
            }
            Self::UnexpectedTrailingTokens => formatter.write_str("unexpected trailing tokens"),
            Self::NestingLimitExceeded => write!(
                formatter,
                "condition syntax nesting exceeds the limit of {MAX_CONDITION_SYNTAX_NESTING}"
            ),
        }
    }
}

pub(crate) fn parse_condition_expression(
    path: &str,
    line: u32,
    base_column: usize,
    text: &str,
) -> Result<ConditionExpression, ParseError> {
    let tokens = Lexer::new(path, line, base_column, text).lex(LexContext::Condition)?;
    let mut parser = Parser::new(path, tokens);
    let expression = parser.parse_or()?;
    parser.expect_end()?;
    Ok(expression)
}

pub(crate) fn parse_grouped_condition(
    path: &str,
    line: u32,
    base_column: usize,
    text: &str,
) -> Result<ConditionExpression, ParseError> {
    debug_assert!(text.starts_with('('));
    let tokens = Lexer::new(path, line, base_column, text).lex(LexContext::Condition)?;
    let mut parser = Parser::new(path, tokens);
    let expression = parser.parse_primary()?;
    parser.expect_end()?;
    Ok(expression)
}

pub(crate) fn parse_condition_call(
    path: &str,
    line: u32,
    base_column: usize,
    text: &str,
) -> Result<ConditionCall, ParseError> {
    let tokens = Lexer::new(path, line, base_column, text).lex(LexContext::Call)?;
    let mut parser = Parser::new(path, tokens);
    let call = parser.parse_call()?;
    parser.expect_end()?;
    Ok(call)
}
