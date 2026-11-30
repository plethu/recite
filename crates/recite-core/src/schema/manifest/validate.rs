use crate::lexical::is_symbol;
use crate::{Diagnostic, DiagnosticArgumentValue, SourceSpan};

use crate::schema::{
    MetadataContextSelector, MetadataDomainDefinition, ProjectSchema, SchemaTypeRef,
    schema_diagnostic,
};

use super::diagnostics::{DUPLICATE_DEFINITION, INVALID_TYPE_REFERENCE, MALFORMED_SHAPE};

#[derive(Clone, Debug)]
pub(crate) struct PendingTypeReference {
    pub(crate) owner: String,
    pub(crate) type_ref: SchemaTypeRef,
    pub(crate) span: SourceSpan,
}

#[derive(Clone, Debug)]
pub(crate) struct PendingDomainReference {
    pub(crate) owner: String,
    pub(crate) domain: String,
    pub(crate) require_flat: bool,
    pub(crate) span: SourceSpan,
}

pub(crate) fn validate_type_references(
    schema: &ProjectSchema,
    pending_type_refs: &[PendingTypeReference],
    diagnostics: &mut Vec<Diagnostic>,
) {
    for pending in pending_type_refs {
        validate_type_ref(schema, diagnostics, pending);
    }
}

pub(crate) fn validate_domain_references(
    schema: &ProjectSchema,
    pending_domain_refs: &[PendingDomainReference],
    diagnostics: &mut Vec<Diagnostic>,
) {
    for pending in pending_domain_refs {
        match schema.metadata_domains.get(&pending.domain) {
            Some(MetadataDomainDefinition::Flat(_)) => {}
            Some(MetadataDomainDefinition::Contextual(_)) if pending.require_flat => {
                diagnostics.push(schema_diagnostic(
                    INVALID_TYPE_REFERENCE,
                    "diagnostic-schema-004-contextual-domain-for-flat",
                    format!(
                        "{} references contextual metadata domain '{}', but a flat domain is required",
                        pending.owner, pending.domain
                    ),
                    pending.span.clone(),
                    [
                        (
                            "owner",
                            DiagnosticArgumentValue::String(pending.owner.clone()),
                        ),
                        (
                            "domain",
                            DiagnosticArgumentValue::String(pending.domain.clone()),
                        ),
                    ],
                ));
            }
            Some(MetadataDomainDefinition::Contextual(_)) => {}
            None => diagnostics.push(schema_diagnostic(
                INVALID_TYPE_REFERENCE,
                "diagnostic-schema-004-unknown-metadata-domain",
                format!(
                    "{} references unknown metadata domain '{}'",
                    pending.owner, pending.domain
                ),
                pending.span.clone(),
                [
                    (
                        "owner",
                        DiagnosticArgumentValue::String(pending.owner.clone()),
                    ),
                    (
                        "domain",
                        DiagnosticArgumentValue::String(pending.domain.clone()),
                    ),
                ],
            )),
        }
    }
}

fn validate_type_ref(
    schema: &ProjectSchema,
    diagnostics: &mut Vec<Diagnostic>,
    pending: &PendingTypeReference,
) {
    match &pending.type_ref {
        SchemaTypeRef::Enum(name) if !schema.types.contains_key(name) => {
            diagnostics.push(schema_diagnostic(
                INVALID_TYPE_REFERENCE,
                "diagnostic-schema-004-unknown-enum",
                format!("{} references unknown enum type '{name}'", pending.owner),
                pending.span.clone(),
                [
                    (
                        "owner",
                        DiagnosticArgumentValue::String(pending.owner.clone()),
                    ),
                    ("name", DiagnosticArgumentValue::String(name.clone())),
                ],
            ));
        }
        SchemaTypeRef::Registry(name) if !schema.registries.contains_key(name) => {
            diagnostics.push(schema_diagnostic(
                INVALID_TYPE_REFERENCE,
                "diagnostic-schema-004-unknown-registry",
                format!("{} references unknown registry '{name}'", pending.owner),
                pending.span.clone(),
                [
                    (
                        "owner",
                        DiagnosticArgumentValue::String(pending.owner.clone()),
                    ),
                    ("name", DiagnosticArgumentValue::String(name.clone())),
                ],
            ));
        }
        SchemaTypeRef::Array(inner) => validate_type_ref(
            schema,
            diagnostics,
            &PendingTypeReference {
                owner: pending.owner.clone(),
                type_ref: (**inner).clone(),
                span: pending.span.clone(),
            },
        ),
        _ => {}
    }
}

pub(crate) fn duplicate_definition(
    diagnostics: &mut Vec<Diagnostic>,
    kind: &str,
    name: &str,
    span: SourceSpan,
) {
    diagnostics.push(schema_diagnostic(
        DUPLICATE_DEFINITION,
        "diagnostic-schema-003-duplicate-definition",
        format!("duplicate {kind} definition '{name}'"),
        span,
        [
            ("kind", DiagnosticArgumentValue::String(kind.to_owned())),
            ("name", DiagnosticArgumentValue::String(name.to_owned())),
        ],
    ));
}

pub(crate) fn validate_non_empty_string(
    diagnostics: &mut Vec<Diagnostic>,
    field: &str,
    value: &str,
    span: SourceSpan,
) -> bool {
    if value.is_empty() || value.trim().is_empty() {
        diagnostics.push(schema_diagnostic(
            MALFORMED_SHAPE,
            "diagnostic-schema-001-empty-value",
            format!("{field} must not be empty"),
            span,
            [("field", DiagnosticArgumentValue::String(field.to_owned()))],
        ));
        return false;
    }

    true
}

pub(crate) fn validate_manifest_name(
    diagnostics: &mut Vec<Diagnostic>,
    field: &str,
    value: &str,
    span: SourceSpan,
) -> bool {
    if is_symbol(value) {
        return true;
    }

    diagnostics.push(schema_diagnostic(
        MALFORMED_SHAPE,
        "diagnostic-schema-001-invalid-name",
        format!("{field} must be an identifier-like schema name"),
        span,
        [("field", DiagnosticArgumentValue::String(field.to_owned()))],
    ));
    false
}

pub(crate) fn parse_metadata_context_selector(value: &str) -> Option<MetadataContextSelector> {
    match value {
        "field:speaker" => Some(MetadataContextSelector::FieldSpeaker),
        _ => value
            .strip_prefix("metadata:")
            .filter(|name| is_symbol(name))
            .map(|name| MetadataContextSelector::MetadataKey(name.to_owned())),
    }
}
