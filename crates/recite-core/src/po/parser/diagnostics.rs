use self::builder::{field_name, header_message, plural_message};
use super::types::{PoDiagnosticKind, PoFieldTarget};
use crate::diagnostic_contracts::{arguments, po as po_contracts};
use crate::{
    Diagnostic, SourceSpan,
    po::{PluralArm, PluralRuleError},
};

mod builder;
mod markup;

pub(super) use builder::{error, error_span};
pub(super) use markup::MarkupDiagnostic;

/// A typed cause projected into legacy messages and structured presentations.
pub(super) enum PoDiagnostic {
    ExpectedDirective,
    ExpectedQuotedString,
    MissingField(&'static str),
    DuplicateField(PoFieldTarget),
    QuotedContinuationWithoutField,
    UnexpectedTextAfterQuotedString,
    UnterminatedQuotedString,
    UnsupportedEscape(String),
    InvalidStableId(String),
    PlaceholderMismatch(String),
    InvalidPluralArms(PoPluralDiagnostic),
    InvalidHeader(PoHeaderDiagnostic),
    InvalidFieldOrder(PoFieldTarget),
    DuplicateKey {
        context: String,
        source_text: String,
    },
    Markup(MarkupDiagnostic),
}

pub(super) enum PoPluralDiagnostic {
    ContiguousArms,
    ExpectedArm(PluralArm),
    RequiresPluralSource,
    Count { expected: usize, actual: usize },
    InvalidArm(String),
}

pub(super) enum PoHeaderDiagnostic {
    MultipleHeaders,
    MissingColon(String),
    DuplicateOrEmpty(String),
    InvalidPluralForms,
    InvalidPluralRule(PluralRuleError),
    PluralHeaderRequired,
}

impl PoDiagnostic {
    fn diagnostic(self, span: SourceSpan) -> Diagnostic {
        let message = self.message();
        match &self {
            Self::ExpectedDirective => po_contracts::EXPECTED_DIRECTIVE.error(message, span, ()),
            Self::ExpectedQuotedString => {
                po_contracts::EXPECTED_QUOTED_STRING.error(message, span, ())
            }
            Self::MissingField(field) => po_contracts::MISSING_FIELD.error(
                message,
                span,
                arguments::Field {
                    field: (*field).to_owned(),
                },
            ),
            Self::DuplicateField(target) => po_contracts::DUPLICATE_FIELD.error(
                message,
                span,
                arguments::Field {
                    field: field_name(*target),
                },
            ),
            Self::QuotedContinuationWithoutField => {
                po_contracts::QUOTED_WITHOUT_FIELD.error(message, span, ())
            }
            Self::UnexpectedTextAfterQuotedString => {
                po_contracts::UNEXPECTED_TRAILING_TEXT.error(message, span, ())
            }
            Self::UnterminatedQuotedString => {
                po_contracts::UNTERMINATED_QUOTED_STRING.error(message, span, ())
            }
            Self::UnsupportedEscape(value) => po_contracts::UNSUPPORTED_ESCAPE.error(
                message,
                span,
                arguments::Escape {
                    escape: value.clone(),
                },
            ),
            Self::InvalidFieldOrder(target) => po_contracts::INVALID_FIELD_ORDER.error(
                message,
                span,
                arguments::Value {
                    value: format!("unexpected {target:?}"),
                },
            ),
            Self::InvalidStableId(value) => po_contracts::INVALID_STABLE_ID.error(
                message,
                span,
                arguments::Context {
                    context: value.clone(),
                },
            ),
            Self::DuplicateKey {
                context,
                source_text,
            } => po_contracts::DUPLICATE_KEY.error(
                message,
                span,
                arguments::ContextSourceText {
                    context: context.clone(),
                    source_text: source_text.clone(),
                },
            ),
            Self::PlaceholderMismatch(value) => po_contracts::PLACEHOLDER_MISMATCH.error(
                message,
                span,
                arguments::Detail {
                    detail: value.clone(),
                },
            ),
            Self::InvalidPluralArms(cause) => match cause {
                PoPluralDiagnostic::ContiguousArms => {
                    po_contracts::PLURAL_CONTIGUOUS_ARMS.error(message, span, ())
                }
                PoPluralDiagnostic::ExpectedArm(expected) => po_contracts::PLURAL_EXPECTED_ARM
                    .error(
                        message,
                        span,
                        arguments::Expected {
                            expected: expected.index(),
                        },
                    ),
                PoPluralDiagnostic::RequiresPluralSource => {
                    po_contracts::PLURAL_REQUIRES_SOURCE.error(message, span, ())
                }
                PoPluralDiagnostic::Count { expected, actual } => po_contracts::PLURAL_COUNT.error(
                    message,
                    span,
                    arguments::ExpectedActual {
                        expected: *expected,
                        actual: *actual,
                    },
                ),
                PoPluralDiagnostic::InvalidArm(keyword) => po_contracts::PLURAL_INVALID_ARM.error(
                    message,
                    span,
                    arguments::Keyword {
                        keyword: keyword.clone(),
                    },
                ),
            },
            Self::InvalidHeader(cause) => {
                match cause {
                    PoHeaderDiagnostic::MultipleHeaders => {
                        po_contracts::MULTIPLE_HEADERS.error(message, span, ())
                    }
                    PoHeaderDiagnostic::MissingColon(line) => po_contracts::HEADER_MISSING_COLON
                        .error(message, span, arguments::Line { line: line.clone() }),
                    PoHeaderDiagnostic::DuplicateOrEmpty(key) => {
                        po_contracts::HEADER_DUPLICATE_OR_EMPTY.error(
                            message,
                            span,
                            arguments::Key { key: key.clone() },
                        )
                    }
                    PoHeaderDiagnostic::InvalidPluralForms => {
                        po_contracts::INVALID_PLURAL_FORMS.error(message, span, ())
                    }
                    PoHeaderDiagnostic::InvalidPluralRule(reason) => {
                        po_contracts::INVALID_PLURAL_RULE.error(
                            message,
                            span,
                            arguments::Detail {
                                detail: reason.to_string(),
                            },
                        )
                    }
                    PoHeaderDiagnostic::PluralHeaderRequired => {
                        po_contracts::PLURAL_HEADER_REQUIRED.error(message, span, ())
                    }
                }
            }
            Self::Markup(cause) => cause.diagnostic(message, span),
        }
    }

    fn kind(&self) -> PoDiagnosticKind {
        match self {
            Self::ExpectedDirective => PoDiagnosticKind::ExpectedDirective,
            Self::ExpectedQuotedString => PoDiagnosticKind::ExpectedQuotedString,
            Self::MissingField(field) => PoDiagnosticKind::MissingField(field),
            Self::DuplicateField(target) => PoDiagnosticKind::DuplicateField(field_name(*target)),
            Self::QuotedContinuationWithoutField => {
                PoDiagnosticKind::QuotedContinuationWithoutField
            }
            Self::UnexpectedTextAfterQuotedString => {
                PoDiagnosticKind::UnexpectedTextAfterQuotedString
            }
            Self::UnterminatedQuotedString => PoDiagnosticKind::UnterminatedQuotedString,
            Self::UnsupportedEscape(value) => PoDiagnosticKind::UnsupportedEscape(value.clone()),
            Self::InvalidStableId(value) => PoDiagnosticKind::InvalidStableId(value.clone()),
            Self::PlaceholderMismatch(value) => {
                PoDiagnosticKind::PlaceholderMismatch(value.clone())
            }
            Self::InvalidPluralArms(cause) => {
                PoDiagnosticKind::InvalidPluralArms(plural_message(cause))
            }
            Self::InvalidHeader(PoHeaderDiagnostic::InvalidPluralRule(reason)) => {
                PoDiagnosticKind::InvalidPluralRule(reason.clone())
            }
            Self::InvalidHeader(cause) => PoDiagnosticKind::InvalidHeader(header_message(cause)),
            Self::InvalidFieldOrder(target) => {
                PoDiagnosticKind::InvalidFieldOrder(format!("unexpected {target:?}"))
            }
            Self::DuplicateKey {
                context,
                source_text,
            } => PoDiagnosticKind::DuplicateKey(format!(
                "context `{context}` and msgid `{source_text}`"
            )),
            Self::Markup(cause) => cause.kind(),
        }
    }

    fn message(&self) -> String {
        match self {
            Self::ExpectedDirective => "expected PO directive".to_owned(),
            Self::ExpectedQuotedString => "expected quoted PO string".to_owned(),
            Self::MissingField(field) => format!("entry is missing {field}"),
            Self::DuplicateField(target) => format!("duplicate PO field {}", field_name(*target)),
            Self::QuotedContinuationWithoutField => {
                "quoted continuation without a PO field".to_owned()
            }
            Self::UnexpectedTextAfterQuotedString => {
                "unexpected text after quoted PO string".to_owned()
            }
            Self::UnterminatedQuotedString => "unterminated quoted PO string".to_owned(),
            Self::UnsupportedEscape(value) => format!("unsupported PO escape {value}"),
            Self::InvalidStableId(value) => format!("invalid stable PO context `{value}`"),
            Self::PlaceholderMismatch(value) => format!("PO placeholder mismatch: {value}"),
            Self::InvalidPluralArms(cause) => plural_message(cause),
            Self::InvalidHeader(cause) => header_message(cause),
            Self::InvalidFieldOrder(target) => {
                format!("invalid PO field order: unexpected {target:?}")
            }
            Self::DuplicateKey {
                context,
                source_text,
            } => {
                format!("duplicate PO catalogue key: context `{context}` and msgid `{source_text}`")
            }
            Self::Markup(cause) => cause.message(),
        }
    }
}
