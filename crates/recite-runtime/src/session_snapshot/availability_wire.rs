//! The flat record that encodes [`DialogueChoiceAvailabilitySnapshot`].

use serde::{Deserialize, Serialize};

use super::{
    DialogueChoiceAvailabilityReasonSnapshot, DialogueChoiceAvailabilityReasonTreeSnapshot,
    DialogueChoiceAvailabilitySnapshot,
};

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct AvailabilityRecord {
    is_available: bool,
    primary_reason: Option<DialogueChoiceAvailabilityReasonSnapshot>,
    reason_tree: Option<DialogueChoiceAvailabilityReasonTreeSnapshot>,
}

#[derive(Debug, thiserror::Error)]
#[error("an available choice cannot carry unavailability reasons")]
pub(super) struct AvailableChoiceHasReasons;

impl TryFrom<AvailabilityRecord> for DialogueChoiceAvailabilitySnapshot {
    type Error = AvailableChoiceHasReasons;

    fn try_from(record: AvailabilityRecord) -> Result<Self, Self::Error> {
        match record {
            AvailabilityRecord {
                is_available: true,
                primary_reason: None,
                reason_tree: None,
            } => Ok(Self::Available),
            AvailabilityRecord {
                is_available: true, ..
            } => Err(AvailableChoiceHasReasons),
            AvailabilityRecord {
                is_available: false,
                primary_reason,
                reason_tree,
            } => Ok(Self::unavailable(primary_reason, reason_tree)),
        }
    }
}

impl From<DialogueChoiceAvailabilitySnapshot> for AvailabilityRecord {
    fn from(snapshot: DialogueChoiceAvailabilitySnapshot) -> Self {
        match snapshot {
            DialogueChoiceAvailabilitySnapshot::Available => Self {
                is_available: true,
                primary_reason: None,
                reason_tree: None,
            },
            DialogueChoiceAvailabilitySnapshot::Unavailable(reasons) => Self {
                is_available: false,
                primary_reason: reasons.primary_reason,
                reason_tree: reasons.reason_tree,
            },
        }
    }
}
