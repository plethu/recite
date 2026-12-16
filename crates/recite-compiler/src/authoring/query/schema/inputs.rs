use recite_core::{SourceSpan, ast::InterpolationType, schema::ProjectSchema};

use super::super::context::InputSlot;
use super::super::types::{
    CompletionCandidate, CompletionCandidateDetail, CompletionCandidateKind,
};

pub(super) fn candidates(
    schema: &ProjectSchema,
    slot: InputSlot,
    span: &SourceSpan,
    output: &mut Vec<CompletionCandidate>,
) {
    let fits = |value_type: InterpolationType| match slot {
        InputSlot::Placeholder => true,
        InputSlot::PluralCount => value_type == InterpolationType::Integer,
    };
    output.extend(
        schema
            .inputs
            .iter()
            .filter(|(_, input)| fits(input.value_type))
            .map(|(name, input)| {
                CompletionCandidate::new(
                    name.clone(),
                    CompletionCandidateKind::Input,
                    CompletionCandidateDetail::Input(input.value_type),
                    span.clone(),
                )
            }),
    );
}
