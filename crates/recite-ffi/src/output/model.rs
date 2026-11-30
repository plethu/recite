use std::fmt;

use crate::tagged_value::TaggedValue;
use recite_runtime::DialoguePluralResolutionOutcome;
use rmp_serde::encode;
use serde::Serialize;

pub(crate) const BATCH_FORMAT_VERSION: u16 = 0;

#[derive(Serialize)]
pub(crate) struct FfiOutputBatch {
    pub batch_format_version: u16,
    pub events: Vec<FfiEvent>,
}

/// Serialization failed while building a host-facing output batch.
///
/// This remains private to the FFI implementation. The C ABI flattens it to
/// the stable dialogue-fault status only after the encoder has returned.
#[derive(Debug)]
pub(crate) struct FfiOutputEncodeError {
    pub(super) source: encode::Error,
}

impl fmt::Display for FfiOutputEncodeError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "failed to encode FFI output batch: {}",
            self.source
        )
    }
}

impl std::error::Error for FfiOutputEncodeError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        Some(&self.source)
    }
}

#[derive(Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub(crate) enum FfiEvent {
    Line(FfiLine),
    Prompt {
        line: Option<FfiLine>,
        choices: Vec<FfiChoice>,
    },
    Effect(FfiEffect),
    End {
        deferred_effects: Vec<FfiEffect>,
    },
}

#[derive(Serialize)]
pub(crate) struct FfiLine {
    pub id: String,
    pub source_text: String,
    pub text: String,
    pub speaker: Option<String>,
    pub metadata: Vec<FfiMetadata>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub plural: Option<FfiPlural>,
}

#[derive(Serialize)]
pub(crate) struct FfiPlural {
    pub singular_source_text: String,
    pub plural_source_text: String,
    pub count: i64,
    pub selected_arm: usize,
    pub resolution: FfiPluralResolution,
}

/// Flat plural resolution record. Its fields are private so that only `new`,
/// which derives the arms and match data from one outcome, builds it.
#[derive(Serialize)]
pub(crate) struct FfiPluralResolution {
    attempts: Vec<FfiPluralAttempt>,
    matched_locale: Option<String>,
    matched_context: Option<String>,
    matched_key: Option<String>,
    matched_arm: Option<usize>,
    source_fallback_arm: Option<usize>,
    outcome: &'static str,
}

impl FfiPluralResolution {
    pub(crate) fn new(
        attempts: Vec<FfiPluralAttempt>,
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
pub(crate) struct FfiPluralAttempt {
    pub locale: String,
    pub context: String,
    pub key: String,
    pub selected_arm: Option<usize>,
    pub outcome: &'static str,
}

#[derive(Serialize)]
pub(crate) struct FfiMetadata {
    pub key: String,
    pub value: FfiMetaValue,
}

#[derive(Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub(crate) enum FfiMetaValue {
    String { value: String },
    Integer { value: i64 },
    Float { value: f64 },
    Boolean { value: bool },
    Array { values: Vec<FfiScalar> },
}

#[derive(Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub(crate) enum FfiScalar {
    String { value: String },
    Integer { value: i64 },
    Float { value: f64 },
    Boolean { value: bool },
}

#[derive(Serialize)]
pub(crate) struct FfiChoice {
    pub id: String,
    pub source_text: String,
    pub text: String,
    pub metadata: Vec<FfiMetadata>,
    pub echo: FfiEcho,
    pub availability: FfiAvailability,
}

#[derive(Serialize)]
pub(crate) struct FfiEcho {
    pub kind: &'static str,
    pub explicit_line_id: Option<String>,
}

/// Flat availability record. Its fields are private so that only the two
/// constructors, which cannot pair an available choice with reasons, build it.
#[derive(Serialize)]
pub(crate) struct FfiAvailability {
    is_available: bool,
    primary_reason: Option<FfiAvailabilityReason>,
    reason_tree: Option<FfiReasonTree>,
}

impl FfiAvailability {
    pub(crate) const fn available() -> Self {
        Self {
            is_available: true,
            primary_reason: None,
            reason_tree: None,
        }
    }

    pub(crate) const fn unavailable(
        primary_reason: Option<FfiAvailabilityReason>,
        reason_tree: Option<FfiReasonTree>,
    ) -> Self {
        Self {
            is_available: false,
            primary_reason,
            reason_tree,
        }
    }
}

#[derive(Serialize)]
pub(crate) struct FfiAvailabilityReason {
    pub id: String,
    pub source_text: String,
    pub text: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub origin: Option<FfiReasonOrigin>,
    pub args: Vec<FfiReasonArg>,
}

#[derive(Serialize)]
pub(crate) struct FfiReasonArg {
    pub name: String,
    pub value: TaggedValue,
}

#[derive(Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub(crate) enum FfiReasonOrigin {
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
pub(crate) enum FfiReasonTree {
    All { children: Vec<FfiReasonTree> },
    Any { children: Vec<FfiReasonTree> },
    Reason(FfiAvailabilityReason),
    RequirementSourceText { text: String },
}

#[derive(Serialize)]
pub(crate) struct FfiEffect {
    pub id: String,
    pub mode: &'static str,
    pub function: String,
    pub args: Vec<TaggedValue>,
    pub source_file: String,
    pub source_line: u32,
    pub source_col: u32,
}
