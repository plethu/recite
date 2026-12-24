use crate::diagnostic_contracts::arguments;
use crate::diagnostic_contracts::schema::manifest as manifest_contracts;
use crate::lexical::{NameProblem, check_name, visible_character};
use crate::{Diagnostic, SourceSpan};

use crate::schema::{MetadataDomainDefinition, ProjectSchema, SchemaTypeRef};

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
    let Err(problem) = check_name(value) else {
        return true;
    };
    diagnostics.push(invalid_name(field, value, span, problem));
    false
}

/// Other names can have a `.`, but it ends a tag's name in text. ASCII names with one still load,
/// because schemas could already declare them.
pub(crate) fn validate_markup_name(
    diagnostics: &mut Vec<Diagnostic>,
    value: &str,
    span: SourceSpan,
) -> bool {
    let field = "markup name";
    if let Some(offset) = value.find('.').filter(|_| !value.is_ascii()) {
        let problem = NameProblem::Character {
            offset,
            character: '.',
        };
        diagnostics.push(invalid_name(field, value, span, problem));
        return false;
    }
    validate_manifest_name(diagnostics, field, value, span)
}

fn not_a_name(field: &str, span: SourceSpan) -> Diagnostic {
    manifest_contracts::INVALID_NAME.error(
        format!("{field} must be an identifier-like schema name"),
        span,
        arguments::Field {
            field: field.to_owned(),
        },
    )
}

fn invalid_name(field: &str, name: &str, span: SourceSpan, problem: NameProblem) -> Diagnostic {
    match problem {
        NameProblem::Empty => not_a_name(field, span),
        NameProblem::Character { character, .. } => {
            let character = visible_character(character);
            manifest_contracts::NAME_CHARACTER.error(
                format!("{field} can't have '{character}' there"),
                span,
                arguments::FieldCharacter {
                    field: field.to_owned(),
                    character,
                },
            )
        }
        NameProblem::FullWidth {
            character, ascii, ..
        } => manifest_contracts::NAME_FULL_WIDTH
            .error(
                format!("{field} has a full-width '{character}'"),
                span,
                arguments::FieldCharacter {
                    field: field.to_owned(),
                    character: character.to_string(),
                },
            )
            .with_help_presentation(manifest_contracts::NAME_SUGGESTION.presentation(
                arguments::Suggestion {
                    suggestion: ascii.to_string(),
                },
            )),
        NameProblem::NotNormalized { normalized } => manifest_contracts::NAME_NOT_NORMALIZED
            .error(
                format!("{field} `{name}` is stored in an unusual form, so it may not match the same name elsewhere"),
                span,
                arguments::FieldName {
                    field: field.to_owned(),
                    name: name.to_owned(),
                },
            )
            .with_help_presentation(manifest_contracts::NAME_NORMALIZED.presentation(
                arguments::Suggestion {
                    suggestion: normalized,
                },
            )),
    }
}
