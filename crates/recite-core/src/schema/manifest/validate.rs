use crate::diagnostic_contracts::arguments;
use crate::diagnostic_contracts::schema::manifest as manifest_contracts;
use crate::lexical::is_symbol;
use crate::{Diagnostic, SourceSpan};

use crate::schema::{
    MetadataContextSelector, MetadataDomainDefinition, ProjectSchema, SchemaTypeRef,
};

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
                diagnostics.push(
                    manifest_contracts::CONTEXTUAL_DOMAIN_FOR_FLAT.error(
                        format!(
                            "{} references contextual metadata domain '{}', but a flat domain is required",
                            pending.owner,
                            pending.domain,
                        ),
                        pending.span.clone(),
                        arguments::OwnerDomain {
                            owner: pending.owner.clone(),
                            domain: pending.domain.clone(),
                        },
                    ),
                );
            }
            Some(MetadataDomainDefinition::Contextual(_)) => {}
            None => diagnostics.push(manifest_contracts::UNKNOWN_METADATA_DOMAIN.error(
                format!(
                    "{} references unknown metadata domain '{}'",
                    pending.owner, pending.domain
                ),
                pending.span.clone(),
                arguments::OwnerDomain {
                    owner: pending.owner.clone(),
                    domain: pending.domain.clone(),
                },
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
            diagnostics.push(manifest_contracts::UNKNOWN_ENUM.error(
                format!("{} references unknown enum type '{name}'", pending.owner),
                pending.span.clone(),
                arguments::OwnerName {
                    owner: pending.owner.clone(),
                    name: name.clone(),
                },
            ));
        }
        SchemaTypeRef::Registry(name) if !schema.registries.contains_key(name) => {
            diagnostics.push(manifest_contracts::UNKNOWN_REGISTRY.error(
                format!("{} references unknown registry '{name}'", pending.owner),
                pending.span.clone(),
                arguments::OwnerName {
                    owner: pending.owner.clone(),
                    name: name.clone(),
                },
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
    diagnostics.push(manifest_contracts::DUPLICATE_DEFINITION.error(
        format!("duplicate {kind} definition '{name}'"),
        span,
        arguments::KindName {
            kind: kind.to_owned(),
            name: name.to_owned(),
        },
    ));
}

pub(crate) fn validate_non_empty_string(
    diagnostics: &mut Vec<Diagnostic>,
    field: &str,
    value: &str,
    span: SourceSpan,
) -> bool {
    if value.is_empty() || value.trim().is_empty() {
        diagnostics.push(manifest_contracts::EMPTY_VALUE.error(
            format!("{field} must not be empty"),
            span,
            arguments::Field {
                field: field.to_owned(),
            },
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

    diagnostics.push(manifest_contracts::INVALID_NAME.error(
        format!("{field} must be an identifier-like schema name"),
        span,
        arguments::Field {
            field: field.to_owned(),
        },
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
