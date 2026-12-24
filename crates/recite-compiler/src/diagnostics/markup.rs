use recite_core::diagnostic_contracts::arguments;
use recite_core::diagnostic_contracts::compiler::markup as markup_contracts;
use recite_core::{Diagnostic, DiagnosticSeverity, SourceSpan};

use super::or_lookalike;

pub(crate) use recite_core::markup::MarkupUnbalancedKind as UnbalancedMarkupKind;

pub(crate) fn unknown_markup_tag<'c>(
    tag: &str,
    severity: DiagnosticSeverity,
    span: SourceSpan,
    known: impl IntoIterator<Item = &'c str> + Clone,
) -> Diagnostic {
    let diagnostic = markup_contracts::UNKNOWN_TAG
        .diagnostic(
            severity,
            format!("unknown inline markup tag `{tag}`"),
            span,
            arguments::Tag {
                tag: tag.to_owned(),
            },
        )
        .with_help_presentation(markup_contracts::UNKNOWN_TAG_HELP.presentation(()));
    or_lookalike(diagnostic, tag, known)
}

pub(crate) fn undeclared_markup_pair(tag: &str, span: SourceSpan) -> Diagnostic {
    let arguments = || arguments::Tag {
        tag: tag.to_owned(),
    };
    markup_contracts::UNDECLARED_PAIR
        .diagnostic(
            DiagnosticSeverity::Hint,
            format!("`[{tag}]` is plain text because the schema doesn't declare that tag"),
            span,
            arguments(),
        )
        .with_help_presentation(markup_contracts::UNDECLARED_PAIR_HELP.presentation(arguments()))
}

pub(crate) fn unbalanced_markup_tag(
    tag: &str,
    span: SourceSpan,
    kind: UnbalancedMarkupKind,
    related_opening: Option<SourceSpan>,
) -> Diagnostic {
    let diagnostic = match kind {
        UnbalancedMarkupKind::MissingClosingBracket => markup_contracts::UNBALANCED_BRACKET.error(
            "unbalanced inline markup tag `[`: missing closing bracket",
            span,
            (),
        ),
        UnbalancedMarkupKind::Standalone => markup_contracts::UNBALANCED_STANDALONE.error(
            format!(
                "unbalanced inline markup tag `{tag}`: standalone tag does not use a closing tag"
            ),
            span,
            arguments::Tag {
                tag: tag.to_owned(),
            },
        ),
        UnbalancedMarkupKind::NoOpening => markup_contracts::UNBALANCED_NO_OPENING.error(
            format!(
                "unbalanced inline markup tag `{tag}`: closing tag has no matching opening tag"
            ),
            span,
            arguments::Tag {
                tag: tag.to_owned(),
            },
        ),
        UnbalancedMarkupKind::Mismatch { expected } => markup_contracts::UNBALANCED_MISMATCH.error(
            format!(
                "unbalanced inline markup tag `{tag}`: expected closing tag for `{expected}` first"
            ),
            span,
            arguments::TagExpectedTag {
                tag: tag.to_owned(),
                expected_tag: expected,
            },
        ),
    };
    let mut diagnostic =
        diagnostic.with_help_presentation(markup_contracts::UNBALANCED_HELP.presentation(()));
    if let Some(opening) = related_opening {
        diagnostic = diagnostic.with_related_presentations([
            markup_contracts::UNBALANCED_RELATED.related(opening, ())
        ]);
    }
    diagnostic
}

pub(crate) fn missing_markup_closing_tag(tag: &str, span: SourceSpan) -> Diagnostic {
    markup_contracts::MISSING_CLOSING
        .error(
            format!("inline markup tag `{tag}` requires a closing tag"),
            span,
            arguments::Tag {
                tag: tag.to_owned(),
            },
        )
        .with_help_presentation(markup_contracts::MISSING_CLOSING_HELP.presentation(
            arguments::Tag {
                tag: tag.to_owned(),
            },
        ))
}

pub(crate) fn invalid_markup_nesting(
    parent: &str,
    child: &str,
    child_span: SourceSpan,
    parent_span: SourceSpan,
) -> Diagnostic {
    markup_contracts::INVALID_NESTING
        .error(
            format!("inline markup tag `{parent}` cannot contain nested tag `{child}`"),
            child_span,
            arguments::ParentChild {
                parent: parent.to_owned(),
                child: child.to_owned(),
            },
        )
        .with_related_presentations([
            markup_contracts::INVALID_NESTING_RELATED.related(parent_span, ())
        ])
        .with_help_presentation(markup_contracts::INVALID_NESTING_HELP.presentation(
            arguments::ParentChild {
                parent: parent.to_owned(),
                child: child.to_owned(),
            },
        ))
}
