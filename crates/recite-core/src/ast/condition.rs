use crate::{ScalarValue, SourceSpan};

/// Boolean condition expression tree.
#[derive(Clone, Debug, PartialEq)]
pub enum ConditionExpression {
    Call(ConditionCall),
    And(ConditionGroup),
    Or(ConditionGroup),
    Not(ConditionUnary),
    Grouped(ConditionUnary),
}

impl ConditionExpression {
    /// Visits every call in the expression, in source order.
    pub fn visit_calls<'a>(&'a self, visitor: &mut impl FnMut(&'a ConditionCall)) {
        match self {
            Self::Call(call) => visitor(call),
            Self::And(group) | Self::Or(group) => {
                for expression in &group.expressions {
                    expression.visit_calls(visitor);
                }
            }
            Self::Not(unary) | Self::Grouped(unary) => unary.expression.visit_calls(visitor),
        }
    }

    #[must_use]
    pub fn call(function: impl Into<String>, args: Vec<CallArgument>, span: SourceSpan) -> Self {
        Self::Call(ConditionCall::new(function, args, span))
    }

    #[must_use]
    pub fn and(expressions: Vec<ConditionExpression>, span: SourceSpan) -> Self {
        Self::And(ConditionGroup::new(expressions, span))
    }

    #[must_use]
    pub fn or(expressions: Vec<ConditionExpression>, span: SourceSpan) -> Self {
        Self::Or(ConditionGroup::new(expressions, span))
    }

    #[must_use]
    pub fn not(expression: ConditionExpression, span: SourceSpan) -> Self {
        Self::Not(ConditionUnary::new(expression, span))
    }

    #[must_use]
    pub fn grouped(expression: ConditionExpression, span: SourceSpan) -> Self {
        Self::Grouped(ConditionUnary::new(expression, span))
    }

    #[must_use]
    pub fn span(&self) -> &SourceSpan {
        match self {
            Self::Call(call) => &call.span,
            Self::And(group) | Self::Or(group) => &group.span,
            Self::Not(unary) | Self::Grouped(unary) => &unary.span,
        }
    }
}

/// A source-spanned variadic condition expression group.
#[derive(Clone, Debug, PartialEq)]
pub struct ConditionGroup {
    pub expressions: Vec<ConditionExpression>,
    pub span: SourceSpan,
}

impl ConditionGroup {
    #[must_use]
    pub fn new(expressions: Vec<ConditionExpression>, span: SourceSpan) -> Self {
        Self { expressions, span }
    }
}

/// A source-spanned unary condition expression.
#[derive(Clone, Debug, PartialEq)]
pub struct ConditionUnary {
    pub expression: Box<ConditionExpression>,
    pub span: SourceSpan,
}

impl ConditionUnary {
    #[must_use]
    pub fn new(expression: ConditionExpression, span: SourceSpan) -> Self {
        Self {
            expression: Box::new(expression),
            span,
        }
    }
}

/// A condition-language function call.
#[derive(Clone, Debug, PartialEq)]
pub struct ConditionCall {
    pub function: String,
    pub function_span: Option<SourceSpan>,
    pub args: Vec<CallArgument>,
    pub span: SourceSpan,
}

impl ConditionCall {
    #[must_use]
    pub fn new(function: impl Into<String>, args: Vec<CallArgument>, span: SourceSpan) -> Self {
        Self {
            function: function.into(),
            function_span: None,
            args,
            span,
        }
    }

    #[must_use]
    pub fn with_function_span(mut self, function_span: SourceSpan) -> Self {
        self.function_span = Some(function_span);
        self
    }
}

/// One argument of a call, given by position or by its parameter's name.
#[derive(Clone, Debug, PartialEq)]
pub struct CallArgument {
    pub name: Option<ArgumentName>,
    pub value: Argument,
    /// Where the value is written, without the name.
    pub value_span: Option<SourceSpan>,
}

impl CallArgument {
    #[must_use]
    pub fn with_name(mut self, name: ArgumentName) -> Self {
        self.name = Some(name);
        self
    }

    #[must_use]
    pub fn with_value_span(mut self, span: SourceSpan) -> Self {
        self.value_span = Some(span);
        self
    }
}

impl From<Argument> for CallArgument {
    fn from(value: Argument) -> Self {
        Self {
            name: None,
            value,
            value_span: None,
        }
    }
}

impl From<ScalarValue> for CallArgument {
    fn from(value: ScalarValue) -> Self {
        Argument::from(value).into()
    }
}

/// The parameter a named argument is for.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ArgumentName {
    pub text: String,
    pub span: SourceSpan,
}

impl ArgumentName {
    #[must_use]
    pub fn new(text: impl Into<String>, span: SourceSpan) -> Self {
        Self {
            text: text.into(),
            span,
        }
    }
}

/// A typed source argument. Bare identifiers are distinct from string literals.
#[derive(Clone, Debug, PartialEq)]
pub enum Argument {
    Identifier(String),
    Value(ScalarValue),
}

impl Argument {
    #[must_use]
    pub fn identifier(value: impl Into<String>) -> Self {
        Self::Identifier(value.into())
    }
}

impl From<ScalarValue> for Argument {
    fn from(value: ScalarValue) -> Self {
        Self::Value(value)
    }
}
