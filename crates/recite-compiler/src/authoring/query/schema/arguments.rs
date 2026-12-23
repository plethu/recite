use recite_core::{SourceSpan, schema::ProjectSchema};

use super::super::context::OpenCall;
use super::super::types::{
    CompletionCandidate, CompletionCandidateDetail, CompletionCandidateKind,
};

/// The parameters of `call` that have no argument yet.
pub(super) fn name_candidates(
    schema: &ProjectSchema,
    call: &OpenCall,
    span: &SourceSpan,
    output: &mut Vec<CompletionCandidate>,
) {
    let params = schema
        .conditions
        .get(&call.function)
        .map(|condition| &condition.params)
        .or_else(|| {
            schema
                .effects
                .get(&call.function)
                .map(|effect| &effect.params)
        });
    output.extend(
        params
            .into_iter()
            .flatten()
            .skip(call.by_position)
            .filter(|parameter| !call.named.contains(&parameter.name))
            .map(|parameter| {
                CompletionCandidate::new(
                    parameter.name.clone(),
                    CompletionCandidateKind::ArgumentName,
                    CompletionCandidateDetail::Argument {
                        type_ref: parameter.type_ref.clone(),
                        assigned: call.assigned,
                    },
                    span.clone(),
                )
            }),
    );
}
