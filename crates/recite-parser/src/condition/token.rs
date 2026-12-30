use recite_core::SourceSpan;

#[derive(Clone, Debug, PartialEq)]
pub(super) enum TokenKind {
    Ident(String),
    String(String),
    Integer(i64),
    Float(f64),
    Boolean(bool),
    And(OperatorSpelling),
    Or(OperatorSpelling),
    Not(OperatorSpelling),
    LeftParen,
    RightParen,
    Comma,
    Equals,
    End,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum OperatorSpelling {
    Word,
    Symbol,
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Token {
    pub(super) kind: TokenKind,
    pub(super) span: SourceSpan,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum TokenKindDiscriminant {
    Ident,
    String,
    Integer,
    Float,
    Boolean,
    And,
    Or,
    Not,
    LeftParen,
    RightParen,
    Comma,
    Equals,
    End,
}

impl TokenKind {
    /// The word this token was read from, for a place where keywords are ordinary names.
    pub(super) fn word(&self) -> Option<&str> {
        match self {
            Self::Ident(word) => Some(word),
            Self::And(OperatorSpelling::Word) => Some("and"),
            Self::Or(OperatorSpelling::Word) => Some("or"),
            Self::Not(OperatorSpelling::Word) => Some("not"),
            Self::Boolean(true) => Some("true"),
            Self::Boolean(false) => Some("false"),
            _ => None,
        }
    }

    pub(super) fn discriminant(&self) -> TokenKindDiscriminant {
        match self {
            Self::Ident(_) => TokenKindDiscriminant::Ident,
            Self::String(_) => TokenKindDiscriminant::String,
            Self::Integer(_) => TokenKindDiscriminant::Integer,
            Self::Float(_) => TokenKindDiscriminant::Float,
            Self::Boolean(_) => TokenKindDiscriminant::Boolean,
            Self::And(_) => TokenKindDiscriminant::And,
            Self::Or(_) => TokenKindDiscriminant::Or,
            Self::Not(_) => TokenKindDiscriminant::Not,
            Self::LeftParen => TokenKindDiscriminant::LeftParen,
            Self::RightParen => TokenKindDiscriminant::RightParen,
            Self::Comma => TokenKindDiscriminant::Comma,
            Self::Equals => TokenKindDiscriminant::Equals,
            Self::End => TokenKindDiscriminant::End,
        }
    }
}
