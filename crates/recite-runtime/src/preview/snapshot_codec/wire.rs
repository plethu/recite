use recite_core::po::PluralArm;
use serde::{Deserialize, Serialize};

use crate::snapshot::DialogueContentFingerprintSnapshot;
use crate::snapshot::DialogueSessionSnapshot;

#[path = "status.rs"]
mod status;

pub(super) use status::{StatusWire, WaitingForChoiceWire, WaitingForEffectWire};

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct SnapshotWire {
    pub(super) version: u16,
    pub(super) asset_revision: Option<AssetRevisionWire>,
    pub(super) session: DialogueSessionSnapshot,
    pub(super) initial_block: Option<String>,
    pub(super) locale: Option<String>,
    pub(super) variant: Option<String>,
    pub(super) next_condition_id: crate::preview::PreviewConditionRequestId,
    pub(super) state: StateWire,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct StateWire {
    pub(super) asset_id: String,
    pub(super) block: Option<String>,
    pub(super) locale: Option<String>,
    pub(super) selected_choices: Vec<String>,
    pub(super) deferred_effects: Vec<EffectWire>,
    pub(super) restart_required: Option<RequirementWire>,
    pub(super) status: StatusWire,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct RequirementWire {
    pub(super) active_asset: String,
    pub(super) replacement_asset: String,
    pub(super) active_revision: Option<AssetRevisionWire>,
    pub(super) replacement_revision: Option<AssetRevisionWire>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct AssetRevisionWire {
    pub(super) asset_id: String,
    pub(super) payload_fingerprint: DialogueContentFingerprintSnapshot,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct PromptWire {
    pub(super) block: String,
    pub(super) line: Option<String>,
    pub(super) choices: Vec<String>,
    pub(super) plural_arm_count: Option<usize>,
    pub(super) line_projection: Option<LineWire>,
    pub(super) choice_projection: Vec<ChoiceWire>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct LineWire {
    pub(super) id: String,
    pub(super) source_text: String,
    pub(super) text: String,
    pub(super) speaker: Option<String>,
    pub(super) metadata: Vec<MetadataWire>,
    pub(super) plural: Option<PluralWire>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct MetadataWire {
    pub(super) key: String,
    pub(super) value: ValueWire,
    pub(super) source_span: Option<super::span::SpanWire>,
    pub(super) key_span: Option<super::span::SpanWire>,
    pub(super) value_span: Option<super::span::SpanWire>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub(super) enum ValueWire {
    Scalar(ArgumentWire),
    Array(Vec<ArgumentWire>),
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct PluralWire {
    pub(super) singular_source_text: String,
    pub(super) plural_source_text: String,
    pub(super) count: i64,
    pub(super) selected_arm: PluralArm,
    pub(super) resolution: PluralResolutionWire,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct PluralResolutionWire {
    pub(super) attempts: Vec<PluralAttemptWire>,
    pub(super) matched_locale: Option<String>,
    pub(super) matched_context: Option<String>,
    pub(super) matched_key: Option<String>,
    pub(super) matched_arm: Option<PluralArm>,
    pub(super) source_fallback_arm: Option<PluralArm>,
    pub(super) outcome: PluralOutcomeWire,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct PluralAttemptWire {
    pub(super) locale: String,
    pub(super) context: String,
    pub(super) key: String,
    pub(super) selected_arm: Option<PluralArm>,
    pub(super) outcome: PluralOutcomeWire,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
pub(super) enum PluralOutcomeWire {
    MissingPluralForms,
    MissingEntry,
    MissingTranslation,
    Matched,
    Translated,
    EnglishSourceFallback,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct ChoiceWire {
    pub(super) id: String,
    pub(super) source_text: String,
    pub(super) text: String,
    pub(super) availability: crate::snapshot::DialogueChoiceAvailabilitySnapshot,
    pub(super) metadata: Vec<MetadataWire>,
    pub(super) echo: EchoWire,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) enum EchoWire {
    None,
    SelectedText,
    ExplicitLine(String),
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct EffectWire {
    pub(super) id: String,
    pub(super) mode: DialogueEffectModeWire,
    pub(super) function: String,
    pub(super) args: Vec<ArgumentWire>,
    pub(super) source_span: super::span::SpanWire,
}

/// Preview snapshot spelling of [`recite_core::ast::EffectMode`].
///
/// Kept separate because preview snapshots serialise externally tagged
/// variant names (`"Deferred"`), unlike session snapshots; changing that
/// representation would break saved preview snapshots.
#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
pub(super) enum DialogueEffectModeWire {
    Deferred,
    Immediate,
    Blocking,
}

/// Preview snapshot spelling of a dialogue argument.
///
/// Kept separate from the session snapshot argument because preview snapshots
/// use serde's externally tagged representation; changing it would break saved
/// preview snapshots.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) enum ArgumentWire {
    Identifier(String),
    String(String),
    Integer(i64),
    Float(f64),
    Boolean(bool),
}
