use super::super::super::raw::RawMetadataOccurrence;
use super::reference::type_ref_name;
use super::selector::{selector_metadata_target, validate_metadata_key_target};
use super::{AvailabilityReasonContext, CandidateMetadataContext};
use crate::Diagnostic;
use crate::diagnostic_contracts::arguments;
use crate::diagnostic_contracts::schema::projection as projection_contracts;
use crate::schema::{MetadataOccurrence, SchemaProjectionSelector, SchemaTypeRef};

#[derive(Clone, Copy)]
pub(super) enum CandidateKind {
    Line,
    Choice,
    Effect,
    Block,
    Project,
}

pub(super) fn validate_candidate_source(
    diagnostics: &mut Vec<Diagnostic>,
    projector: &str,
    input: &str,
    selector: &SchemaProjectionSelector,
    candidate: CandidateKind,
    span: crate::SourceSpan,
) {
    let valid = match (selector, candidate) {
        (SchemaProjectionSelector::MetadataKey { target, .. }, CandidateKind::Line)
        | (SchemaProjectionSelector::MetadataSet { target, .. }, CandidateKind::Line) => {
            *target == crate::schema::MetadataTarget::Line
        }
        (SchemaProjectionSelector::MetadataKey { target, .. }, CandidateKind::Choice)
        | (SchemaProjectionSelector::MetadataSet { target, .. }, CandidateKind::Choice) => {
            *target == crate::schema::MetadataTarget::Choice
        }
        (SchemaProjectionSelector::MetadataKey { target, .. }, CandidateKind::Block)
        | (SchemaProjectionSelector::MetadataSet { target, .. }, CandidateKind::Block) => {
            *target == crate::schema::MetadataTarget::Block
        }
        (SchemaProjectionSelector::MetadataKey { target, .. }, CandidateKind::Project)
        | (SchemaProjectionSelector::MetadataSet { target, .. }, CandidateKind::Project) => {
            *target == crate::schema::MetadataTarget::Project
        }
        (SchemaProjectionSelector::RuntimeEvent { kind }, CandidateKind::Effect) => {
            kind == "effect"
        }
        (SchemaProjectionSelector::RuntimeEvent { .. }, _) => true,
        _ => false,
    };
    if !valid {
        diagnostics.push(projection_contracts::CANDIDATE_SOURCE.error(
            format!(
                "projector '{projector}' input '{input}' uses an incompatible candidate id source"
            ),
            span,
            arguments::ProjectorInput {
                projector: projector.to_owned(),
                input: input.to_owned(),
            },
        ));
    }
}

pub(super) fn validate_candidate_metadata_source(
    diagnostics: &mut Vec<Diagnostic>,
    context: CandidateMetadataContext<'_>,
    span: crate::SourceSpan,
) {
    let Some(target) = selector_metadata_target(context.selector) else {
        diagnostics.push(
            projection_contracts::CANDIDATE_NO_TARGET.error(
                format!(
                    "projector '{}' input '{}' reads candidate metadata but its selector has no metadata target",
                    context.projector,
                    context.input,
                ),
                span,
                arguments::ProjectorInput {
                    projector: context.projector.to_owned(),
                    input: context.input.to_owned(),
                },
            ),
        );
        return;
    };
    let Some(metadata) = validate_metadata_key_target(
        diagnostics,
        context.schema,
        context.projector,
        context.key,
        target,
        span.clone(),
    ) else {
        return;
    };
    if !metadata.repeatable && !matches!(context.occurrence, MetadataOccurrence::Only) {
        diagnostics.push(
            projection_contracts::OCCURRENCE_REPEAT.error(
                format!(
                    "projector '{}' input '{}' uses repeated occurrence '{}' for non-repeatable metadata key '{}'",
                    context.projector,
                    context.input,
                    occurrence_name(context.occurrence),
                    context.key,
                ),
                span.clone(),
                arguments::ProjectorInputOccurrenceKey {
                    projector: context.projector.to_owned(),
                    input: context.input.to_owned(),
                    occurrence: occurrence_name(context.occurrence).to_owned(),
                    key: context.key.to_owned(),
                },
            ),
        );
    }
    match context.occurrence {
        MetadataOccurrence::All => {
            let SchemaTypeRef::Array(inner) = context.type_ref else {
                diagnostics.push(projection_contracts::OCCURRENCE_ALL_TYPE.error(
                    format!(
                        "projector '{}' input '{}' uses occurrence 'all' but has non-array type {}",
                        context.projector,
                        context.input,
                        type_ref_name(context.type_ref)
                    ),
                    span,
                    arguments::ProjectorInputTypeRef {
                        projector: context.projector.to_owned(),
                        input: context.input.to_owned(),
                        type_ref: type_ref_name(context.type_ref),
                    },
                ));
                return;
            };
            if **inner != metadata.type_ref {
                diagnostics.push(candidate_type_mismatch(&context, &metadata.type_ref, span));
            }
        }
        _ if matches!(context.type_ref, SchemaTypeRef::Array(_)) => {
            diagnostics.push(projection_contracts::OCCURRENCE_ARRAY.error(
                format!(
                    "projector '{}' input '{}' uses array type {} without occurrence 'all'",
                    context.projector,
                    context.input,
                    type_ref_name(context.type_ref)
                ),
                span,
                arguments::ProjectorInputTypeRef {
                    projector: context.projector.to_owned(),
                    input: context.input.to_owned(),
                    type_ref: type_ref_name(context.type_ref),
                },
            ))
        }
        _ if *context.type_ref != metadata.type_ref => {
            diagnostics.push(candidate_type_mismatch(&context, &metadata.type_ref, span));
        }
        _ => {}
    }
}

fn candidate_type_mismatch(
    context: &CandidateMetadataContext<'_>,
    actual: &SchemaTypeRef,
    span: crate::SourceSpan,
) -> Diagnostic {
    let expected = type_ref_name(context.type_ref);
    let actual = type_ref_name(actual);
    projection_contracts::CANDIDATE_TYPE_MISMATCH.error(
        format!(
            "projector '{}' input '{}' expects {expected}, but metadata key '{}' has {actual}",
            context.projector, context.input, context.key,
        ),
        span,
        arguments::ProjectorInputExpectedKeyActual {
            projector: context.projector.to_owned(),
            input: context.input.to_owned(),
            expected,
            key: context.key.to_owned(),
            actual,
        },
    )
}

pub(super) fn validate_availability_reason_arg_source(
    diagnostics: &mut Vec<Diagnostic>,
    context: AvailabilityReasonContext<'_>,
    span: crate::SourceSpan,
) {
    let SchemaProjectionSelector::AvailabilityReason { reason_id } = context.selector else {
        diagnostics.push(
            projection_contracts::REASON_NO_SELECTOR.error(
                format!(
                    "projector '{}' input '{}' reads an availability reason argument but its selector is not availability_reason",
                    context.projector,
                    context.input,
                ),
                span,
                arguments::ProjectorInput {
                    projector: context.projector.to_owned(),
                    input: context.input.to_owned(),
                },
            ),
        );
        return;
    };
    let Some(reason) = context.schema.availability_reasons.get(reason_id) else {
        return;
    };
    let Some(param) = reason
        .params
        .iter()
        .find(|param| param.name == context.name)
    else {
        diagnostics.push(projection_contracts::REASON_ARG.error(
            format!(
                "projector '{}' input '{}' references unknown availability reason argument '{}'",
                context.projector, context.input, context.name
            ),
            span,
            arguments::ProjectorInputName {
                projector: context.projector.to_owned(),
                input: context.input.to_owned(),
                name: context.name.to_owned(),
            },
        ));
        return;
    };
    if &param.type_ref != context.type_ref {
        diagnostics.push(
            projection_contracts::REASON_TYPE.error(
                format!(
                    "projector '{}' input '{}' expects {}, but availability reason argument '{}' has {}",
                    context.projector,
                    context.input,
                    type_ref_name(context.type_ref),
                    context.name,
                    type_ref_name(&param.type_ref),
                ),
                span,
                arguments::ProjectorInputNameExpectedActual {
                    projector: context.projector.to_owned(),
                    input: context.input.to_owned(),
                    name: context.name.to_owned(),
                    expected: type_ref_name(context.type_ref),
                    actual: type_ref_name(&param.type_ref),
                },
            ),
        );
    }
}

pub(super) fn lower_occurrence(
    diagnostics: &mut Vec<Diagnostic>,
    projector: &str,
    input: &str,
    raw: Option<RawMetadataOccurrence>,
    span: crate::SourceSpan,
) -> MetadataOccurrence {
    match raw {
        None => MetadataOccurrence::Only,
        Some(RawMetadataOccurrence::Named(name)) if name == "only" => MetadataOccurrence::Only,
        Some(RawMetadataOccurrence::Named(name)) if name == "first" => MetadataOccurrence::First,
        Some(RawMetadataOccurrence::Named(name)) if name == "last" => MetadataOccurrence::Last,
        Some(RawMetadataOccurrence::Named(name)) if name == "all" => MetadataOccurrence::All,
        Some(RawMetadataOccurrence::Index(index)) => MetadataOccurrence::Index(index.index),
        Some(RawMetadataOccurrence::Named(name)) => {
            diagnostics.push(
                projection_contracts::OCCURRENCE.error(
                    format!(
                        "projector '{projector}' input '{input}' uses unsupported metadata occurrence '{name}'",
                    ),
                    span,
                    arguments::ProjectorInputName {
                        projector: projector.to_owned(),
                        input: input.to_owned(),
                        name,
                    },
                ),
            );
            MetadataOccurrence::Only
        }
    }
}

fn occurrence_name(occurrence: &MetadataOccurrence) -> &'static str {
    match occurrence {
        MetadataOccurrence::Only => "only",
        MetadataOccurrence::First => "first",
        MetadataOccurrence::Last => "last",
        MetadataOccurrence::Index(_) => "index",
        MetadataOccurrence::All => "all",
    }
}
