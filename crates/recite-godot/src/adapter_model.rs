use recite_core::{MetadataEntry, SourceSpan, Value};
use recite_runtime::{
    ChoiceAvailability, ChoiceAvailabilityReason, ChoiceAvailabilityReasonArg,
    ChoiceAvailabilityReasonOrigin, ChoiceAvailabilityReasonTree, DialogueArgument,
};

pub(crate) fn source_span_parts(span: &SourceSpan) -> (&str, u32, u32, Option<(u32, u32)>) {
    (
        &span.file,
        span.start.line(),
        span.start.column(),
        span.end.map(|end| (end.line(), end.column())),
    )
}

pub(crate) fn metadata_entries(entries: &[MetadataEntry]) -> Vec<(&str, &Value)> {
    entries
        .iter()
        .map(|entry| (entry.key.as_str(), &entry.value))
        .collect()
}

pub(crate) fn reason_origin_kind(origin: &ChoiceAvailabilityReasonOrigin) -> &'static str {
    match origin {
        ChoiceAvailabilityReasonOrigin::ConditionCall { .. } => "condition_call",
        ChoiceAvailabilityReasonOrigin::RequirementExpression { .. } => "requirement_expression",
    }
}

pub(crate) fn availability_summary(availability: &ChoiceAvailability) -> (bool, bool, bool) {
    (
        availability.is_available,
        availability.primary_reason.is_some(),
        availability.reason_tree.is_some(),
    )
}

pub(crate) fn reason_tree_kind(tree: &ChoiceAvailabilityReasonTree) -> &'static str {
    match tree {
        ChoiceAvailabilityReasonTree::All(_) => "all",
        ChoiceAvailabilityReasonTree::Any(_) => "any",
        ChoiceAvailabilityReasonTree::Reason(_) => "reason",
        ChoiceAvailabilityReasonTree::RequirementSourceText(_) => "requirement_source_text",
    }
}

pub(crate) fn reason_arg_parts(arg: &ChoiceAvailabilityReasonArg) -> (&str, &DialogueArgument) {
    (arg.name.as_str(), &arg.value)
}

pub(crate) fn reason_id_text(reason: &ChoiceAvailabilityReason) -> (&str, &str, &str) {
    (
        reason.id.as_str(),
        reason.source_text.as_str(),
        reason.text.as_str(),
    )
}
