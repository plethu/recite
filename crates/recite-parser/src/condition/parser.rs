use recite_core::{
    ScalarValue, SourceSpan,
    ast::{Argument, ArgumentName, CallArgument, ConditionCall, ConditionExpression},
};

use super::token::{Token, TokenKind, TokenKindDiscriminant};
use super::{MAX_CONDITION_SYNTAX_NESTING, ParseError, ParseErrorKind};

pub(super) struct Parser<'a> {
    path: &'a str,
    tokens: Vec<Token>,
    cursor: usize,
    nesting: u8,
}

impl<'a> Parser<'a> {
    pub(super) fn new(path: &'a str, tokens: Vec<Token>) -> Self {
        Self {
            path,
            tokens,
            cursor: 0,
            nesting: 0,
        }
    }

    pub(super) fn parse_or(&mut self) -> Result<ConditionExpression, ParseError> {
        let first = self.parse_and()?;
        let first_span = first.span().clone();
        let mut last_span = first_span.clone();
        let mut expressions = vec![first];

        while self.at(TokenKindDiscriminant::Or) {
            self.bump();
            let expression = self.parse_and()?;
            last_span = expression.span().clone();
            expressions.push(expression);
        }

        if expressions.len() == 1 {
            return Ok(expressions.remove(0));
        }

        let span = join_spans(self.path, &first_span, &last_span);
        Ok(ConditionExpression::or(expressions, span))
    }

    fn parse_and(&mut self) -> Result<ConditionExpression, ParseError> {
        let first = self.parse_unary()?;
        let first_span = first.span().clone();
        let mut last_span = first_span.clone();
        let mut expressions = vec![first];

        while self.at(TokenKindDiscriminant::And) {
            self.bump();
            let expression = self.parse_unary()?;
            last_span = expression.span().clone();
            expressions.push(expression);
        }

        if expressions.len() == 1 {
            return Ok(expressions.remove(0));
        }

        let span = join_spans(self.path, &first_span, &last_span);
        Ok(ConditionExpression::and(expressions, span))
    }

    fn parse_unary(&mut self) -> Result<ConditionExpression, ParseError> {
        if self.at(TokenKindDiscriminant::Not) {
            let not = self.bump().clone();
            let expression = self.parse_nested(&not.span, Self::parse_unary)?;
            let span = join_spans(self.path, &not.span, expression.span());
            return Ok(ConditionExpression::not(expression, span));
        }

        self.parse_primary()
    }

    pub(super) fn parse_primary(&mut self) -> Result<ConditionExpression, ParseError> {
        if self.at(TokenKindDiscriminant::LeftParen) {
            let left = self.bump().clone();
            let expression = self.parse_nested(&left.span, Self::parse_or)?;
            let right = self
                .expect(
                    TokenKindDiscriminant::RightParen,
                    ParseErrorKind::ExpectedRightParen,
                )?
                .clone();
            let span = join_spans(self.path, &left.span, &right.span);
            return Ok(ConditionExpression::grouped(expression, span));
        }

        let call = self.parse_call()?;
        Ok(ConditionExpression::Call(call))
    }

    fn parse_nested(
        &mut self,
        span: &SourceSpan,
        parse: fn(&mut Self) -> Result<ConditionExpression, ParseError>,
    ) -> Result<ConditionExpression, ParseError> {
        if self.nesting >= MAX_CONDITION_SYNTAX_NESTING {
            return Err(ParseError::new(
                span.clone(),
                ParseErrorKind::NestingLimitExceeded,
            ));
        }
        self.nesting += 1;
        let result = parse(self);
        self.nesting -= 1;
        result
    }

    pub(super) fn parse_call(&mut self) -> Result<ConditionCall, ParseError> {
        let function = match &self.current().kind {
            TokenKind::Ident(function) => function.clone(),
            TokenKind::End => {
                return Err(ParseError::new(
                    self.current().span.clone(),
                    ParseErrorKind::ExpectedFunctionCall,
                ));
            }
            _ => {
                return Err(ParseError::new(
                    self.current().span.clone(),
                    ParseErrorKind::ExpectedFunctionCall,
                ));
            }
        };
        let function_span = self.bump().span.clone();
        self.expect(
            TokenKindDiscriminant::LeftParen,
            ParseErrorKind::ExpectedFunctionNameParen,
        )?;

        let mut args = Vec::<CallArgument>::new();
        if !self.at(TokenKindDiscriminant::RightParen) {
            loop {
                let argument_span = self.current().span.clone();
                let argument = self.parse_argument()?;
                if argument.name.is_none() && args.last().is_some_and(|last| last.name.is_some()) {
                    return Err(ParseError::new(
                        argument_span,
                        ParseErrorKind::PositionalAfterNamed,
                    ));
                }
                args.push(argument);
                if !self.at(TokenKindDiscriminant::Comma) {
                    break;
                }
                self.bump();
            }
        }

        let right = self
            .expect(
                TokenKindDiscriminant::RightParen,
                ParseErrorKind::ExpectedRightParen,
            )?
            .clone();
        let span = join_spans(self.path, &function_span, &right.span);
        Ok(ConditionCall::new(function, args, span).with_function_span(function_span))
    }

    fn parse_argument(&mut self) -> Result<CallArgument, ParseError> {
        let name = self.parse_argument_name();
        let (value, span) = self.parse_argument_value()?;
        let argument = CallArgument::from(value).with_value_span(span);
        Ok(match name {
            Some(name) => argument.with_name(name),
            None => argument,
        })
    }

    fn parse_argument_name(&mut self) -> Option<ArgumentName> {
        let next = self.tokens.get(self.cursor + 1)?;
        if next.kind != TokenKind::Equals {
            return None;
        }
        let token = self.current();
        let name = ArgumentName::new(token.kind.word()?, token.span.clone());
        self.cursor += 2;
        Some(name)
    }

    fn parse_argument_value(&mut self) -> Result<(Argument, SourceSpan), ParseError> {
        let token = self.current().clone();
        let span = token.span;
        match token.kind {
            TokenKind::Ident(value) => {
                self.bump();
                Ok((Argument::identifier(value), span))
            }
            TokenKind::String(value) => {
                self.bump();
                Ok((ScalarValue::from(value).into(), span))
            }
            TokenKind::Integer(value) => {
                self.bump();
                Ok((ScalarValue::from(value).into(), span))
            }
            TokenKind::Float(value) => {
                self.bump();
                Ok((ScalarValue::from(value).into(), span))
            }
            TokenKind::Boolean(value) => {
                self.bump();
                Ok((ScalarValue::from(value).into(), span))
            }
            _ => Err(ParseError::new(
                span,
                ParseErrorKind::ExpectedScalarArgument,
            )),
        }
    }

    pub(super) fn expect_end(&mut self) -> Result<(), ParseError> {
        if self.at(TokenKindDiscriminant::End) {
            return Ok(());
        }

        Err(ParseError::new(
            self.current().span.clone(),
            ParseErrorKind::UnexpectedTrailingTokens,
        ))
    }

    fn expect(
        &mut self,
        expected: TokenKindDiscriminant,
        error_kind: ParseErrorKind,
    ) -> Result<&Token, ParseError> {
        if self.at(expected) {
            return Ok(self.bump());
        }

        Err(ParseError::new(self.current().span.clone(), error_kind))
    }

    fn at(&self, kind: TokenKindDiscriminant) -> bool {
        self.current().kind.discriminant() == kind
    }

    fn current(&self) -> &Token {
        &self.tokens[self.cursor]
    }

    fn bump(&mut self) -> &Token {
        let token = &self.tokens[self.cursor];
        self.cursor += 1;
        token
    }
}

fn join_spans(path: &str, start: &SourceSpan, end: &SourceSpan) -> SourceSpan {
    let end_position = end.end.unwrap_or(end.start);
    SourceSpan::new(path, start.start, Some(end_position))
}
