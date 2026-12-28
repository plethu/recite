//! Which values count as true, for the tools where any value can.
use std::borrow::Cow;

use super::{Asks, Expression, Literal, Question};
use crate::VariableAccess as Access;

/// What a variable holds, as far as it changes what's true.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Kind {
    Number,
    /// How many times something played, which is never less than 0.
    Count,
    Boolean,
    Text,
}

impl Kind {
    pub(crate) const fn of(value: &Literal<'_>) -> Self {
        match value {
            Literal::Text(_) => Self::Text,
            Literal::Number(_) => Self::Number,
            Literal::Boolean(_) => Self::Boolean,
        }
    }
}

impl<'a> Expression<'a> {
    /// This, where a number is true unless it's 0. `text` says when text is.
    pub(crate) fn with_truth(
        self,
        kind: &impl Fn(&str) -> Option<Kind>,
        text: &impl Fn(Cow<'a, str>) -> Result<Self, String>,
    ) -> Result<Self, String> {
        let all = |expressions: Vec<Self>| -> Result<Vec<_>, String> {
            let expressions = expressions.into_iter();
            expressions
                .map(|expression| expression.with_truth(kind, text))
                .collect()
        };
        Ok(match self {
            Self::Not(inner) => inner.with_truth(kind, text)?.negated(),
            Self::All(expressions) => Self::All(all(expressions)?),
            Self::Any(expressions) => Self::Any(all(expressions)?),
            Self::Variable(Question {
                variable,
                asks: Asks::IsTrue,
            }) => match kind(&variable) {
                Some(Kind::Number) => Self::compared_with_zero(variable, Access::Is).negated(),
                Some(Kind::Count) => Self::compared_with_zero(variable, Access::Over),
                Some(Kind::Text) => text(variable)?,
                Some(Kind::Boolean) | None => Self::is_true(variable),
            },
            expression => expression,
        })
    }

    pub(crate) fn negated(self) -> Self {
        match self {
            Self::Not(inner) => *inner,
            expression => Self::Not(expression.into()),
        }
    }

    fn compared_with_zero(variable: Cow<'a, str>, access: Access) -> Self {
        Self::Variable(Question {
            variable,
            asks: Asks::Compares(access, Literal::Number("0".to_owned())),
        })
    }
}
