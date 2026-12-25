//! The parts of a plural rule, for writing it in another language.

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Expr {
    Number(i64),
    N,
    Unary(Unary, Box<Self>),
    Logical(Logical, Box<Self>, Box<Self>),
    Comparison(Comparison, Box<Self>, Box<Self>),
    Arithmetic(Arithmetic, Box<Self>, Box<Self>),
    Conditional(Box<Self>, Box<Self>, Box<Self>),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Unary {
    Not,
    Plus,
    Minus,
}

/// Short-circuit operators, which may leave their right operand unevaluated.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Logical {
    Or,
    And,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Comparison {
    Eq,
    Ne,
    Le,
    Ge,
    Lt,
    Gt,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Arithmetic {
    Add,
    Sub,
    Mul,
    Div,
    Rem,
}
