use bevy_asset::AssetId;
use bevy_ecs::entity::Entity;
use bevy_ecs::message::Message;
use bevy_ecs::world::World;
use recite_adapter::{AdapterError, ReloadFallback, scrollback::AcceptedChoice};
use recite_runtime::DialogueEvent;
use recite_runtime::resume::{ResumeFallback, ResumeReport};

use crate::handlers::Conversation;
use crate::{ReciteDialogueAsset, ReciteRequest};

mod messages;
mod sequence;
pub use messages::{
    OutputPosition, ReciteEffectMessage, ReciteEndingMessage, ReciteErrorMessage,
    ReciteLineMessage, RecitePromptMessage, ReciteResumeFallbackMessage,
};
pub use sequence::OutputSequence;

/// One observed result. Each request gets a monotonic sequence number and an
/// ordered output batch so independent readers see the same runtime order.
#[derive(Message, Clone, Debug)]
#[non_exhaustive]
pub struct ReciteOutput {
    pub sequence: OutputSequence,
    pub value: ReciteOutputValue,
    pub(crate) conversation: Conversation,
}

/// One result of a [`ReciteSession`](crate::ReciteSession), numbered within that session.
#[derive(Message, Clone, Debug)]
#[non_exhaustive]
pub struct ReciteSessionOutput {
    pub session: Entity,
    pub sequence: OutputSequence,
    pub value: ReciteOutputValue,
    pub(crate) conversation: Conversation,
}

/// Proof of an opt-in selection, paired with its ordinary output by session and sequence.
/// The first accepted opt-in choice registers this queue. Call
/// `app.add_message::<ReciteChoiceAccepted>()` at startup if a system needs it every frame.
/// A single presentation owner drains these messages to move each proof into scrollback.
/// Capture the displayed response before sending the request. The ordinary output may already
/// contain the next prompt.
#[derive(Message, Debug)]
#[non_exhaustive]
pub struct ReciteChoiceAccepted {
    /// None for the main conversation.
    pub session: Option<Entity>,
    pub sequence: OutputSequence,
    pub accepted: AcceptedChoice,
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
    /// The session continues using its asset's new revision. Only builds with debug assertions do this.
    /// `events` is what the player is already
    /// looking at as it reads now, so replace the text of the lines and choices with the same IDs.
    Reloaded {
        report: ResumeReport,
        events: Vec<DialogueEvent>,
    },
    /// The session's place isn't in its asset's new revision, so it keeps playing the old one.
    ReloadFallback(ReloadFallback),
    Snapshot(Vec<u8>),
    Ended,
    Error {
        error: AdapterError,
        handle_id: Option<AssetId<ReciteDialogueAsset>>,
    },
}

pub(crate) fn write_output(
    world: &mut World,
    session: Option<Entity>,
    sequence: OutputSequence,
    value: ReciteOutputValue,
    conversation: Conversation,
) {
    messages::project(world, session, sequence, &value);
    if let Some(session) = session {
        world.write_message(ReciteSessionOutput {
            session,
            sequence,
            value,
            conversation,
        });
    } else {
        world.write_message(ReciteOutput {
            sequence,
            value,
            conversation,
        });
    }
}
