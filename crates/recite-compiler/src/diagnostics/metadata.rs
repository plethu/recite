use recite_core::diagnostic_contracts::arguments;
use recite_core::diagnostic_contracts::compiler::metadata as metadata_contracts;
use recite_core::{
    Diagnostic, SourceSpan,
    schema::{MetadataTarget, SchemaTypeRef},
};

pub(crate) fn unknown_metadata_key(key: &str, span: SourceSpan) -> Diagnostic {
    metadata_contracts::UNKNOWN_KEY
        .error(
            format!("unknown metadata key `{key}`"),
            span,
            arguments::Key {
                key: key.to_owned(),
            },
        )
        .with_help_presentation(metadata_contracts::UNKNOWN_KEY_HELP.presentation(()))
}

pub(crate) fn invalid_metadata_target(
    key: &str,
    target: MetadataTarget,
    span: SourceSpan,
) -> Diagnostic {
    metadata_contracts::INVALID_TARGET
        .error(
            format!(
                "metadata key `{key}` is not allowed on {}",
                target_token(target)
            ),
            span,
            arguments::KeyTarget {
                key: key.to_owned(),
                target: target_token(target).to_owned(),
            },
        )
        .with_help_presentation(metadata_contracts::INVALID_TARGET_HELP.presentation(()))
}

pub(crate) fn duplicate_metadata_key(key: &str, span: SourceSpan) -> Diagnostic {
    metadata_contracts::DUPLICATE_KEY
        .error(
            format!("metadata key `{key}` is not repeatable"),
            span,
            arguments::Key {
                key: key.to_owned(),
            },
        )
        .with_help_presentation(metadata_contracts::DUPLICATE_KEY_HELP.presentation(()))
}

pub(crate) fn wrong_metadata_value_type(
    key: &str,
    expected: &SchemaTypeRef,
    actual: &str,
    span: SourceSpan,
) -> Diagnostic {
    metadata_contracts::WRONG_VALUE_TYPE
        .error(
            format!(
                "metadata key `{key}` expects {}, but got {actual}",
                display_schema_type_ref(expected),
            ),
            span,
            arguments::KeyExpectedActual {
                key: key.to_owned(),
                expected: display_schema_type_ref(expected),
                actual: actual.to_owned(),
            },
        )
        .with_help_presentation(metadata_contracts::WRONG_VALUE_TYPE_HELP.presentation(()))
}

pub(crate) fn invalid_metadata_value(
    key: &str,
    expected: &SchemaTypeRef,
    value: &str,
    span: SourceSpan,
) -> Diagnostic {
    metadata_contracts::INVALID_VALUE
        .error(
            format!(
                "metadata key `{key}` uses unknown {} value `{value}`",
                display_schema_type_ref(expected),
            ),
            span,
            arguments::KeyExpectedValue {
                key: key.to_owned(),
                expected: display_schema_type_ref(expected),
                value: value.to_owned(),
            },
        )
        .with_help_presentation(metadata_contracts::INVALID_VALUE_HELP.presentation(()))
}

pub(crate) fn invalid_metadata_domain_value(
    key: &str,
    domain: &str,
    value: &str,
    span: SourceSpan,
) -> Diagnostic {
    metadata_contracts::INVALID_DOMAIN_VALUE
        .error(
            format!("metadata key `{key}` uses value `{value}` outside metadata domain `{domain}`"),
            span,
            arguments::KeyDomainValue {
                key: key.to_owned(),
                domain: domain.to_owned(),
                value: value.to_owned(),
            },
        )
        .with_help_presentation(metadata_contracts::INVALID_DOMAIN_VALUE_HELP.presentation(()))
}

pub(crate) fn missing_metadata_domain_context(
    key: &str,
    domain: &str,
    selector: &str,
    span: SourceSpan,
) -> Diagnostic {
    let message = format!(
        "metadata key `{key}` cannot resolve selector `{selector}` for metadata domain `{domain}`",
    );
    metadata_contracts::MISSING_DOMAIN_CONTEXT
        .error(
            message,
            span,
            arguments::KeyDomainSelector {
                key: key.to_owned(),
                domain: domain.to_owned(),
                selector: selector.to_owned(),
            },
        )
        .with_help_presentation(metadata_contracts::MISSING_DOMAIN_CONTEXT_HELP.presentation(()))
}

pub(crate) fn malformed_metadata_domain_context(
    key: &str,
    selector: &str,
    span: SourceSpan,
) -> Diagnostic {
    metadata_contracts::MALFORMED_DOMAIN_CONTEXT
        .error(
            format!("metadata key `{key}` has ambiguous or non-symbol selector `{selector}`"),
            span,
            arguments::KeySelector {
                key: key.to_owned(),
                selector: selector.to_owned(),
            },
        )
        .with_help_presentation(metadata_contracts::MALFORMED_DOMAIN_CONTEXT_HELP.presentation(()))
}

fn target_token(target: MetadataTarget) -> &'static str {
    match target {
        MetadataTarget::Block => "block",
        MetadataTarget::Line => "line",
        MetadataTarget::Choice => "choice",
        MetadataTarget::Project => "project",
    }
}

fn display_schema_type_ref(type_ref: &SchemaTypeRef) -> String {
    super::display_schema_type_ref(type_ref)
}
