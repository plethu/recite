use recite_runtime::DialoguePluralResolutionOutcome;
use serde::Serialize;

use super::TaggedValue;

/// The events one session call produced, in order, as hosts receive them.
#[derive(Serialize)]
pub struct HostOutputBatch {
    batch_format_version: u16,
    events: Vec<HostEvent>,
}

impl HostOutputBatch {
    /// Bumped when a tag or field changes meaning, so a host can refuse a batch it can't read.
    pub const FORMAT_VERSION: u16 = 0;

    pub(super) fn from_events(events: Vec<HostEvent>) -> Self {
        Self {
            batch_format_version: Self::FORMAT_VERSION,
            events,
        }
    }
}

#[derive(Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub(super) enum HostEvent {
    Line(HostLine),
    Prompt {
        line: Option<HostLine>,
        choices: Vec<HostChoice>,
    },
    Effect(HostEffect),
    End {
        deferred_effects: Vec<HostEffect>,
    },
}

#[derive(Serialize)]
pub(super) struct HostLine {
    pub(super) id: String,
    pub(super) source_text: String,
    pub(super) text: String,
    pub(super) speaker: Option<String>,
    pub(super) metadata: Vec<HostMetadata>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) plural: Option<HostPlural>,
}

#[derive(Serialize)]
pub(super) struct HostPlural {
    pub(super) singular_source_text: String,
    pub(super) plural_source_text: String,
    pub(super) count: i64,
    pub(super) selected_arm: usize,
    pub(super) resolution: HostPluralResolution,
}

/// Flat plural resolution record. Its fields are private so that only `new`,
/// which derives the arms and match data from one outcome, builds it.
#[derive(Serialize)]
pub(super) struct HostPluralResolution {
    attempts: Vec<HostPluralAttempt>,
    matched_locale: Option<String>,
    matched_context: Option<String>,
    matched_key: Option<String>,
    matched_arm: Option<usize>,
    source_fallback_arm: Option<usize>,
    outcome: &'static str,
}

impl HostPluralResolution {
    pub(super) fn new(
        attempts: Vec<HostPluralAttempt>,
        outcome: &DialoguePluralResolutionOutcome,
        selected_arm: usize,
    ) -> Self {
        let matched = outcome.matched();
        Self {
            attempts,
            matched_locale: matched.map(|matched| matched.locale.to_string()),
            matched_context: matched.map(|matched| matched.context.clone()),
            matched_key: matched.map(|matched| matched.key.clone()),
            matched_arm: outcome.matched_arm(selected_arm),
            source_fallback_arm: outcome.source_fallback_arm(selected_arm),
            outcome: outcome.as_str(),
        }
    }
}

#[derive(Serialize)]
pub(super) struct HostPluralAttempt {
    pub(super) locale: String,
    pub(super) context: String,
    pub(super) key: String,
    pub(super) selected_arm: Option<usize>,
    pub(super) outcome: &'static str,
}

#[derive(Serialize)]
pub(super) struct HostMetadata {
    pub(super) key: String,
    pub(super) value: HostMetaValue,
}

#[derive(Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub(super) enum HostMetaValue {
    String { value: String },
    Integer { value: i64 },
    Float { value: f64 },
    Boolean { value: bool },
    Array { values: Vec<HostScalar> },
}

#[derive(Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub(super) enum HostScalar {
    String { value: String },
    Integer { value: i64 },
    Float { value: f64 },
    Boolean { value: bool },
}

#[derive(Serialize)]
pub(super) struct HostChoice {
    pub(super) id: String,
    pub(super) source_text: String,
    pub(super) text: String,
    pub(super) metadata: Vec<HostMetadata>,
    pub(super) echo: HostEcho,
    pub(super) availability: HostAvailability,
}

#[derive(Serialize)]
pub(super) struct HostEcho {
    pub(super) kind: &'static str,
    pub(super) explicit_line_id: Option<String>,
}

/// Flat availability record. Its fields are private so that only the two
/// constructors, which cannot pair an available choice with reasons, build it.
#[derive(Serialize)]
pub(super) struct HostAvailability {
    is_available: bool,
    primary_reason: Option<HostAvailabilityReason>,
    reason_tree: Option<HostReasonTree>,
}

impl HostAvailability {
    pub(super) const fn available() -> Self {
        Self {
            is_available: true,
            primary_reason: None,
            reason_tree: None,
        }
    }

    pub(super) const fn unavailable(
        primary_reason: Option<HostAvailabilityReason>,
        reason_tree: Option<HostReasonTree>,
    ) -> Self {
        Self {
            is_available: false,
            primary_reason,
            reason_tree,
        }
    }
}

#[derive(Serialize)]
pub(super) struct HostAvailabilityReason {
    pub(super) id: String,
    pub(super) source_text: String,
    pub(super) text: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) origin: Option<HostReasonOrigin>,
    pub(super) args: Vec<HostReasonArg>,
}

#[derive(Serialize)]
pub(super) struct HostReasonArg {
    pub(super) name: String,
    pub(super) value: TaggedValue,
}

#[derive(Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub(super) enum HostReasonOrigin {
    ConditionCall {
        function: String,
        args: Vec<TaggedValue>,
    },
    RequirementExpression {
        source_text: String,
    },
}

#[derive(Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub(super) enum HostReasonTree {
    All { children: Vec<HostReasonTree> },
    Any { children: Vec<HostReasonTree> },
    Reason(HostAvailabilityReason),
    RequirementSourceText { text: String },
}

/// An effect request as hosts receive it, also inside a restored save's fallback.
#[derive(Serialize)]
pub struct HostEffect {
    pub(super) id: String,
    pub(super) mode: &'static str,
    pub(super) function: String,
    pub(super) args: Vec<TaggedValue>,
    pub(super) source_file: String,
    pub(super) source_line: u32,
    pub(super) source_col: u32,
}
