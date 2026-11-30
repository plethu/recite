use crate::diagnostic_contracts::compiler::markup as markup_contracts;
use crate::diagnostic_contracts::{arguments, po as po_contracts};
use crate::{Diagnostic, SourceSpan, markup::MarkupUnbalancedKind, po::PoDiagnosticKind};

pub(crate) enum MarkupDiagnostic {
    UnknownTag(String),
    UnbalancedTag {
        tag: String,
        kind: MarkupUnbalancedKind,
    },
    MissingTag(String),
    AttributeChange {
        tag: String,
        expected: String,
        actual: String,
    },
}

impl MarkupDiagnostic {
    pub(super) fn diagnostic(&self, message: String, span: SourceSpan) -> Diagnostic {
        match self {
            Self::UnknownTag(tag) => po_contracts::MARKUP_NEW_TAG.error(
                message,
                span,
                arguments::Tag { tag: tag.clone() },
            ),
            Self::UnbalancedTag { tag, kind } => {
                match kind {
                    MarkupUnbalancedKind::MissingClosingBracket => {
                        markup_contracts::UNBALANCED_BRACKET.error(message, span, ())
                    }
                    MarkupUnbalancedKind::Standalone => markup_contracts::UNBALANCED_STANDALONE
                        .error(message, span, arguments::Tag { tag: tag.clone() }),
                    MarkupUnbalancedKind::NoOpening => markup_contracts::UNBALANCED_NO_OPENING
                        .error(message, span, arguments::Tag { tag: tag.clone() }),
                    MarkupUnbalancedKind::Mismatch { expected } => {
                        markup_contracts::UNBALANCED_MISMATCH.error(
                            message,
                            span,
                            arguments::TagExpectedTag {
                                tag: tag.clone(),
                                expected_tag: expected.clone(),
                            },
                        )
                    }
                }
            }
            Self::MissingTag(tag) => po_contracts::MARKUP_MISSING_TAG.error(
                message,
                span,
                arguments::Tag { tag: tag.clone() },
            ),
            Self::AttributeChange {
                tag,
                expected,
                actual,
            } => po_contracts::MARKUP_ATTRIBUTE.error(
                message,
                span,
                arguments::TagExpectedActual {
                    tag: tag.clone(),
                    expected: expected.clone(),
                    actual: actual.clone(),
                },
            ),
        }
    }

    pub(super) fn kind(&self) -> PoDiagnosticKind {
        match self {
            Self::UnknownTag(tag) => PoDiagnosticKind::MarkupUnknownTag(tag.clone()),
            Self::UnbalancedTag { tag, kind } => {
                PoDiagnosticKind::MarkupUnbalancedTag(unbalanced_message(tag, kind))
            }
            Self::MissingTag(tag) => PoDiagnosticKind::MarkupMissingTag(tag.clone()),
            Self::AttributeChange {
                tag,
                expected,
                actual,
            } => PoDiagnosticKind::MarkupAttributeChange {
                tag: tag.clone(),
                expected: expected.clone(),
                actual: actual.clone(),
            },
        }
    }

    pub(super) fn message(&self) -> String {
        match self {
            Self::UnknownTag(tag) => {
                format!("translation introduces inline markup tag `{tag}` not present in msgid")
            }
            Self::UnbalancedTag { tag, kind } => unbalanced_message(tag, kind),
            Self::MissingTag(tag) => {
                format!("translation is missing required inline markup tag `{tag}`")
            }
            Self::AttributeChange {
                tag,
                expected,
                actual,
            } => format!(
                "translation changes attributes for inline markup tag `{tag}`: expected `{expected}`, got `{actual}`"
            ),
        }
    }
}

fn unbalanced_message(tag: &str, kind: &MarkupUnbalancedKind) -> String {
    match kind {
        MarkupUnbalancedKind::MissingClosingBracket => {
            "unbalanced inline markup tag `[`: missing closing bracket".to_owned()
        }
        MarkupUnbalancedKind::Standalone => format!(
            "unbalanced inline markup tag `{tag}`: standalone tag does not use a closing tag"
        ),
        MarkupUnbalancedKind::NoOpening => {
            format!("unbalanced inline markup tag `{tag}`: closing tag has no matching opening tag")
        }
        MarkupUnbalancedKind::Mismatch { expected } => format!(
            "unbalanced inline markup tag `{tag}`: expected closing tag for `{expected}` first"
        ),
    }
}
