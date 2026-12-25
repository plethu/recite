use recite_core::{SourceSpan, schema::ProjectSchema};

use super::super::types::{
    CompletionCandidate, CompletionCandidateDetail, CompletionCandidateKind,
};

/// Every declared tag, or for a closing one, only those that need closing.
pub(super) fn candidates(
    schema: &ProjectSchema,
    closes: bool,
    span: &SourceSpan,
    output: &mut Vec<CompletionCandidate>,
) {
    let fitting = schema
        .markup
        .iter()
        .filter(|(_, tag)| !closes || tag.requires_closing);
    output.extend(fitting.map(|(name, _)| {
        CompletionCandidate::new(
            name.clone(),
            CompletionCandidateKind::Markup,
            CompletionCandidateDetail::None,
            span.clone(),
        )
    }));
}
