use recite_core::po::PluralArm;
use recite_core::{ScalarValue, Value};
use recite_runtime::{
    ChoiceAvailability, ChoiceAvailabilityReason, ChoiceAvailabilityReasonOrigin,
    ChoiceAvailabilityReasonTree, ChoiceEchoMode, DialogueEffectRequest, DialogueEvent,
    DialogueLine, DialoguePlural, DialoguePluralResolution,
    localisation::{PluralResolutionAttempt, PluralResolutionOutcome},
};

use super::TaggedValue;
use super::model::{
    HostAvailability, HostAvailabilityReason, HostChoice, HostEcho, HostEffect, HostEvent,
    HostLine, HostMetaValue, HostMetadata, HostOutputBatch, HostPlural, HostPluralAttempt,
    HostPluralResolution, HostReasonArg, HostReasonOrigin, HostReasonTree, HostScalar,
};

impl HostOutputBatch {
    #[must_use]
    pub fn new(events: Vec<DialogueEvent>) -> Self {
        Self::from_events(events.into_iter().map(host_event).collect())
    }
}

impl From<DialogueEffectRequest> for HostEffect {
    fn from(effect: DialogueEffectRequest) -> Self {
        host_effect(effect)
    }
}

fn host_event(event: DialogueEvent) -> HostEvent {
    match event {
        DialogueEvent::Line(line) => HostEvent::Line(host_line(line)),
        DialogueEvent::Prompt { line, choices } => HostEvent::Prompt {
            line: line.map(host_line),
            choices: choices.into_iter().map(host_choice).collect(),
        },
        DialogueEvent::Effect(effect) => HostEvent::Effect(host_effect(effect)),
        DialogueEvent::End { deferred_effects } => HostEvent::End {
            deferred_effects: deferred_effects.into_iter().map(host_effect).collect(),
        },
    }
}

fn host_line(line: DialogueLine) -> HostLine {
    HostLine {
        id: line.id.as_str().to_owned(),
        source_text: line.source_text,
        text: line.text,
        speaker: line.speaker.map(|s| s.as_str().to_owned()),
        metadata: line.metadata.into_iter().map(host_metadata).collect(),
        plural: line.plural.map(host_plural),
    }
}

fn host_plural(plural: DialoguePlural) -> HostPlural {
    let selected_arm = PluralArm::new(plural.selected_arm);
    HostPlural {
        singular_source_text: plural.singular_source_text,
        plural_source_text: plural.plural_source_text,
        count: plural.count,
        selected_arm,
        resolution: host_plural_resolution(plural.resolution, selected_arm),
    }
}

fn host_plural_resolution(
    resolution: DialoguePluralResolution,
    selected_arm: PluralArm,
) -> HostPluralResolution {
    let attempts = resolution
        .attempts
        .into_iter()
        .map(host_plural_attempt)
        .collect();
    HostPluralResolution::new(attempts, &resolution.outcome, selected_arm)
}

fn host_plural_attempt(attempt: PluralResolutionAttempt) -> HostPluralAttempt {
    HostPluralAttempt {
        locale: attempt.locale.into(),
        context: attempt.context,
        key: attempt.key,
        selected_arm: attempt.selected_arm.map(PluralArm::new),
        outcome: plural_outcome_name(&attempt.outcome),
    }
}

fn plural_outcome_name(outcome: &PluralResolutionOutcome) -> &'static str {
    match outcome {
        PluralResolutionOutcome::MissingPluralForms => "missing_plural_forms",
        PluralResolutionOutcome::MissingEntry => "missing_entry",
        PluralResolutionOutcome::MissingTranslation => "missing_translation",
        PluralResolutionOutcome::Matched => "matched",
    }
}

fn host_choice(choice: recite_runtime::DialogueChoice) -> HostChoice {
    HostChoice {
        id: choice.id.as_str().to_owned(),
        source_text: choice.source_text,
        text: choice.text,
        metadata: choice.metadata.into_iter().map(host_metadata).collect(),
        echo: host_echo(choice.echo),
        availability: host_availability(choice.availability),
    }
}

fn host_echo(echo: ChoiceEchoMode) -> HostEcho {
    match echo {
        ChoiceEchoMode::None => HostEcho {
            kind: "none",
            explicit_line_id: None,
        },
        ChoiceEchoMode::SelectedText => HostEcho {
            kind: "selected_text",
            explicit_line_id: None,
        },
        ChoiceEchoMode::ExplicitLine(id) => HostEcho {
            kind: "explicit_line",
            explicit_line_id: Some(id.as_str().to_owned()),
        },
    }
}

fn host_availability(av: ChoiceAvailability) -> HostAvailability {
    match av {
        ChoiceAvailability::Available => HostAvailability::available(),
        ChoiceAvailability::Unavailable(reasons) => HostAvailability::unavailable(
            reasons.primary_reason.map(host_availability_reason),
            reasons.reason_tree.map(host_reason_tree),
        ),
    }
}

fn host_availability_reason(reason: ChoiceAvailabilityReason) -> HostAvailabilityReason {
    HostAvailabilityReason {
        id: reason.id.as_str().to_owned(),
        source_text: reason.source_text,
        text: reason.text,
        origin: reason.origin.map(host_reason_origin),
        args: reason
            .args
            .into_iter()
            .map(|arg| HostReasonArg {
                name: arg.name,
                value: arg.value.into(),
            })
            .collect(),
    }
}

fn host_reason_tree(tree: ChoiceAvailabilityReasonTree) -> HostReasonTree {
    match tree {
        ChoiceAvailabilityReasonTree::All(children) => HostReasonTree::All {
            children: children.into_iter().map(host_reason_tree).collect(),
        },
        ChoiceAvailabilityReasonTree::Any(children) => HostReasonTree::Any {
            children: children.into_iter().map(host_reason_tree).collect(),
        },
        ChoiceAvailabilityReasonTree::Reason(reason) => {
            HostReasonTree::Reason(host_availability_reason(reason))
        }
        ChoiceAvailabilityReasonTree::RequirementSourceText(text) => {
            HostReasonTree::RequirementSourceText { text }
        }
    }
}

fn host_reason_origin(origin: ChoiceAvailabilityReasonOrigin) -> HostReasonOrigin {
    match origin {
        ChoiceAvailabilityReasonOrigin::ConditionCall { function, args } => {
            HostReasonOrigin::ConditionCall {
                function,
                args: args.into_iter().map(TaggedValue::from).collect(),
            }
        }
        ChoiceAvailabilityReasonOrigin::RequirementExpression { source_text } => {
            HostReasonOrigin::RequirementExpression { source_text }
        }
    }
}

fn host_effect(effect: DialogueEffectRequest) -> HostEffect {
    let mode = effect.mode.as_str();
    HostEffect {
        id: effect.id.as_str().to_owned(),
        mode,
        function: effect.function,
        args: effect.args.into_iter().map(TaggedValue::from).collect(),
        source_file: effect.source_span.file,
        source_line: effect.source_span.start.line(),
        source_col: effect.source_span.start.column(),
    }
}

fn host_metadata(entry: recite_core::MetadataEntry) -> HostMetadata {
    HostMetadata {
        key: entry.key,
        value: host_meta_value(entry.value),
    }
}

fn host_meta_value(value: Value) -> HostMetaValue {
    match value {
        Value::Scalar(scalar) => host_scalar_as_meta(scalar),
        Value::Array(items) => HostMetaValue::Array {
            values: items.into_iter().map(host_scalar).collect(),
        },
    }
}

fn host_scalar_as_meta(scalar: ScalarValue) -> HostMetaValue {
    match scalar {
        ScalarValue::String(v) => HostMetaValue::String { value: v },
        ScalarValue::Integer(v) => HostMetaValue::Integer { value: v },
        ScalarValue::Float(v) => HostMetaValue::Float { value: v },
        ScalarValue::Boolean(v) => HostMetaValue::Boolean { value: v },
    }
}

fn host_scalar(scalar: ScalarValue) -> HostScalar {
    match scalar {
        ScalarValue::String(v) => HostScalar::String { value: v },
        ScalarValue::Integer(v) => HostScalar::Integer { value: v },
        ScalarValue::Float(v) => HostScalar::Float { value: v },
        ScalarValue::Boolean(v) => HostScalar::Boolean { value: v },
    }
}
