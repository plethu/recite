use super::super::validate::parse_type_ref;
use super::LoweringContext;
use crate::diagnostic_contracts::arguments;
use crate::diagnostic_contracts::schema::manifest as manifest_contracts;
use crate::schema::SchemaTypeRef;
use crate::{Diagnostic, SourceSpan};

#[derive(Clone, Debug)]
pub(super) enum TypeReferenceContext {
    Metadata {
        metadata: String,
    },
    Parameter {
        parameter: String,
    },
    ProjectionInput {
        projector: String,
        input: String,
    },
    ProjectionOutput {
        projector: String,
        output: String,
        binding: String,
    },
    QueryReturn {
        function: String,
    },
}

pub(super) fn lower_type_reference_at_with_context(
    lowering: &mut LoweringContext<'_>,
    value: &str,
    path: &[String],
    invalid_message: String,
    reference_context: TypeReferenceContext,
) -> (SchemaTypeRef, SourceSpan, bool) {
    let type_ref_span = lowering.value_span_at(path, value);
    lower_type_reference_with_context(
        lowering.diagnostics,
        value,
        type_ref_span,
        invalid_message,
        reference_context,
    )
}

fn lower_type_reference_with_context(
    diagnostics: &mut Vec<Diagnostic>,
    value: &str,
    type_ref_span: SourceSpan,
    invalid_message: String,
    context: TypeReferenceContext,
) -> (SchemaTypeRef, SourceSpan, bool) {
    match parse_type_ref(value) {
        Some(type_ref) => (type_ref, type_ref_span, true),
        None => {
            let span = type_ref_span.clone();
            let type_ref = value.to_owned();
            diagnostics.push(match context {
                TypeReferenceContext::Metadata { metadata } => {
                    manifest_contracts::INVALID_METADATA_TYPE.error(
                        invalid_message,
                        span,
                        arguments::MetadataTypeRef { metadata, type_ref },
                    )
                }
                TypeReferenceContext::Parameter { parameter } => {
                    manifest_contracts::INVALID_PARAMETER_TYPE.error(
                        invalid_message,
                        span,
                        arguments::ParameterTypeRef {
                            parameter,
                            type_ref,
                        },
                    )
                }
                TypeReferenceContext::ProjectionInput { projector, input } => {
                    manifest_contracts::INVALID_PROJECTION_INPUT_TYPE.error(
                        invalid_message,
                        span,
                        arguments::ProjectorInputTypeRef {
                            projector,
                            input,
                            type_ref,
                        },
                    )
                }
                TypeReferenceContext::ProjectionOutput {
                    projector,
                    output,
                    binding,
                } => manifest_contracts::INVALID_PROJECTION_OUTPUT_TYPE.error(
                    invalid_message,
                    span,
                    arguments::ProjectorOutputBindingTypeRef {
                        projector,
                        output,
                        binding,
                        type_ref,
                    },
                ),
                TypeReferenceContext::QueryReturn { function } => {
                    manifest_contracts::INVALID_QUERY_RETURN_TYPE.error(
                        invalid_message,
                        span,
                        arguments::FunctionTypeRef { function, type_ref },
                    )
                }
            });
            (SchemaTypeRef::String, type_ref_span, false)
        }
    }
}
