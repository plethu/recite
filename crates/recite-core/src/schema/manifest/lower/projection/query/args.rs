use super::super::super::super::raw::RawProjectionInputRef;
use super::super::QueryArgumentContext;
use super::super::reference::{lower_input_ref, validate_ref_type};
use crate::diagnostic_contracts::arguments;
use crate::diagnostic_contracts::schema::projection as projection_contracts;
use crate::schema::ProjectionInputRef;
use crate::{Diagnostic, SourceSpan};

pub(super) fn lower_and_validate_query_args(
    diagnostics: &mut Vec<Diagnostic>,
    context: QueryArgumentContext<'_>,
    raw_args: Vec<RawProjectionInputRef>,
    span: &SourceSpan,
) -> Vec<ProjectionInputRef> {
    if raw_args.len() != context.params.len() {
        diagnostics.push(
            projection_contracts::QUERY_ARG_COUNT.error(
                format!(
                    "projector '{}' query '{}' passes {} args to projection query function '{}', expected {}",
                    context.projector,
                    context.query,
                    raw_args.len(),
                    context.function,
                    context.params.len(),
                ),
                span.clone(),
                arguments::ProjectorQueryActualFunctionExpected {
                    projector: context.projector.to_owned(),
                    query: context.query.to_owned(),
                    actual: raw_args.len(),
                    function: context.function.to_owned(),
                    expected: context.params.len(),
                },
            ),
        );
    }
    raw_args
        .into_iter()
        .enumerate()
        .map(|(index, raw)| {
            let input_ref = lower_input_ref(raw);
            if let Some(param) = context.params.get(index) {
                validate_ref_type(
                    diagnostics,
                    super::super::ReferenceTypeContext {
                        projector: context.projector,
                        owner: &format!("query '{}' argument '{}'", context.query, param.name),
                        expected: &param.type_ref,
                        input_types: context.input_types,
                        query_types: context.query_types,
                    },
                    &input_ref,
                    span.clone(),
                );
            }
            input_ref
        })
        .collect()
}
