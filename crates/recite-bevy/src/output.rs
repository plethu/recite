use bevy_asset::AssetId;
use bevy_ecs::entity::Entity;
use bevy_ecs::message::Message;
use recite_adapter::AdapterError;
use recite_runtime::DialogueEvent;
use recite_runtime::resume::{ResumeFallback, ResumeReport};

use crate::{ReciteDialogueAsset, ReciteRequest};
mod sequence;
pub use sequence::OutputSequence;

/// One observed result. Each request gets a monotonic sequence number and an
/// ordered output batch so independent readers see the same runtime order.
#[derive(Message, Clone, Debug)]
#[non_exhaustive]
pub struct ReciteOutput {
    pub sequence: OutputSequence,
    pub value: ReciteOutputValue,
}

/// One result of a [`ReciteSession`](crate::ReciteSession), numbered within that session.
#[derive(Message, Clone, Debug)]
#[non_exhaustive]
pub struct ReciteSessionOutput {
    pub session: Entity,
    pub sequence: OutputSequence,
    pub value: ReciteOutputValue,
}

/// Hands back a request whose entity has no [`ReciteSession`](crate::ReciteSession), because it has
/// despawned or hasn't spawned yet.
#[derive(Message, Clone, Debug)]
#[non_exhaustive]
pub struct ReciteSessionMissing {
    pub session: Entity,
    pub request: ReciteRequest,
}

#[derive(Clone, Debug)]
#[non_exhaustive]
pub enum ReciteOutputValue {
    Dialogue(Vec<DialogueEvent>),
    /// A restored save is active again. `events` is its first batch, which
    /// re-presents a pending prompt or re-emits a pending blocking effect.
    Resumed {
        report: ResumeReport,
        events: Vec<DialogueEvent>,
    },
    /// A save could not resume in the current revision and no session is
    /// active. The fallback returns the saved block and effects.
    ResumeFallback(Box<ResumeFallback>),
    Snapshot(Vec<u8>),
    Ended,
    Error {
        error: AdapterError,
        handle_id: Option<AssetId<ReciteDialogueAsset>>,
    },
}
