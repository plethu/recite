use super::suggestion_help;
use crate::validation::NameSuggestion;
use recite_core::diagnostic_contracts::arguments;
use recite_core::diagnostic_contracts::compiler::match_arms as match_arms_contracts;
use recite_core::{Diagnostic, SourceSpan};

/// A second `:case <variant>` arm for a variant an earlier arm covers.
pub(crate) fn duplicate_match_case(
    variant: &str,
    span: SourceSpan,
    first_span: SourceSpan,
) -> Diagnostic {
    match_arms_contracts::DUPLICATE_CASE
        .error(
            format!("duplicate `:case {variant}` arm is never selected"),
            span,
            arguments::Pattern {
                pattern: variant.to_owned(),
            },
        )
        .with_related_presentations([
            match_arms_contracts::DUPLICATE_CASE_RELATED.related(first_span, ())
        ])
        .with_help_presentation(match_arms_contracts::DUPLICATE_CASE_HELP.presentation(()))
}

/// An arm after the wildcard arm, including a second wildcard.
pub(crate) fn match_case_after_wildcard(
    pattern: &str,
    span: SourceSpan,
    wildcard_span: SourceSpan,
) -> Diagnostic {
    match_arms_contracts::CASE_AFTER_WILDCARD
        .error(
            format!("`:case {pattern}` follows the wildcard arm; `:case _` must be the last arm"),
            span,
            arguments::Pattern {
                pattern: pattern.to_owned(),
            },
        )
        .with_related_presentations([
            match_arms_contracts::CASE_AFTER_WILDCARD_RELATED.related(wildcard_span, ())
        ])
        .with_help_presentation(match_arms_contracts::CASE_AFTER_WILDCARD_HELP.presentation(()))
}

/// A `:case` variant the scrutinee's schema enum does not declare.
pub(crate) fn unknown_match_variant(
    variant: &str,
    enum_name: &str,
    span: SourceSpan,
    suggestion: Option<NameSuggestion<'_>>,
) -> Diagnostic {
    match_arms_contracts::UNKNOWN_VARIANT
        .error(
            format!("`:case {variant}` is not a variant of enum `{enum_name}`"),
            span,
            arguments::PatternEnum {
                pattern: variant.to_owned(),
                r#enum: enum_name.to_owned(),
            },
        )
        .with_help_presentation(match suggestion {
            Some(suggestion) => suggestion_help(
                variant,
                suggestion,
                &match_arms_contracts::UNKNOWN_VARIANT_SUGGESTION,
                str::to_owned,
            ),
            None => match_arms_contracts::UNKNOWN_VARIANT_HELP.presentation(()),
        })
}

/// A `:match` without `:case _` that leaves declared variants without an arm.
pub(crate) fn non_exhaustive_match(
    enum_name: &str,
    missing: &[&str],
    span: SourceSpan,
) -> Diagnostic {
    let missing = missing
        .iter()
        .map(|variant| format!("`{variant}`"))
        .collect::<Vec<_>>()
        .join(", ");
    match_arms_contracts::NON_EXHAUSTIVE
        .error(
            format!("match on enum `{enum_name}` has no arm for {missing}"),
            span,
            arguments::EnumMissing {
                r#enum: enum_name.to_owned(),
                missing,
            },
        )
        .with_help_presentation(match_arms_contracts::NON_EXHAUSTIVE_HELP.presentation(()))
}
