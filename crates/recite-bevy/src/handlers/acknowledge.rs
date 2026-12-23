//! Acknowledging a blocking effect.

use bevy_ecs::entity::Entity;
use bevy_ecs::message::Message;
use bevy_ecs::system::Commands;
use recite_core::EffectId;
use recite_runtime::EffectAck;

/// One run of a conversation in a session. Effect IDs repeat when a conversation is played again,
/// so an acknowledgement also needs this to find the right one.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct Conversation(u64);

impl Conversation {
    pub(crate) fn advance(&mut self) {
        self.0 += 1;
    }
}

/// Lets a conversation continue after a blocking effect.
///
/// It can be kept, for example in a component, until an animation ends. It works once, and does
/// nothing if its conversation has ended since. A conversation waits for as long as this is neither
/// completed nor failed.
#[derive(Debug)]
#[must_use = "a blocking effect holds the conversation until it is completed or failed"]
pub struct ReciteAck(Option<Pending>);

#[derive(Clone, Debug)]
struct Pending {
    effect: EffectId,
    session: Option<Entity>,
    conversation: Conversation,
}

/// Sent by a [`ReciteAck`].
#[derive(Message, Clone, Debug)]
pub(crate) struct Acknowledgement {
    pub(crate) session: Option<Entity>,
    pub(crate) conversation: Conversation,
    pub(crate) effect: EffectId,
    pub(crate) ack: EffectAck,
}

impl ReciteAck {
    pub(super) fn blocking(
        effect: EffectId,
        session: Option<Entity>,
        conversation: Conversation,
    ) -> Self {
        Self(Some(Pending {
            effect,
            session,
            conversation,
        }))
    }

    /// For an effect that doesn't hold the conversation.
    pub(super) const fn unneeded() -> Self {
        Self(None)
    }

    pub fn complete(self, commands: &mut Commands<'_, '_>) {
        self.send(commands, EffectAck::Completed);
    }

    /// The conversation continues as it does after [`complete`](Self::complete). To take another
    /// path, have the dialogue ask a condition.
    pub fn fail(self, commands: &mut Commands<'_, '_>, reason: impl Into<String>) {
        let reason = reason.into();
        self.send(commands, EffectAck::Failed { reason });
    }

    fn send(self, commands: &mut Commands<'_, '_>, ack: EffectAck) {
        if let Some(message) = self.message(ack) {
            commands.write_message(message);
        }
    }

    pub(super) fn message(&self, ack: EffectAck) -> Option<Acknowledgement> {
        let pending = self.0.clone()?;
        Some(Acknowledgement {
            session: pending.session,
            conversation: pending.conversation,
            effect: pending.effect,
            ack,
        })
    }
}
