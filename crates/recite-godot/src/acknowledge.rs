//! Letting a conversation continue after a blocking effect.

use godot::builtin::{Callable, GString};
use godot::classes::{IRefCounted, RefCounted};
use godot::prelude::*;
use recite_runtime::DialogueEffectRequest;

use crate::bindings::ReciteDialogueNode;

/// One delivery of a blocking effect. The same effect gets another each time it plays, so an
/// acknowledgement can't be taken for a later one.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct Delivery(u64);

impl Delivery {
    pub(crate) const fn next(self) -> Self {
        Self(self.0.wrapping_add(1))
    }
}

#[derive(Clone)]
pub(crate) struct Pending {
    pub(crate) node: InstanceId,
    pub(crate) effect: DialogueEffectRequest,
    pub(crate) delivery: Delivery,
}

pub(crate) enum Acknowledgement {
    Completed,
    Failed(GString),
    /// Nothing can complete the effect any more. Its handler stopped on an error, or was freed.
    Lost,
}

impl Pending {
    fn send(self, acknowledgement: Acknowledgement) {
        if let Ok(mut node) = Gd::<ReciteDialogueNode>::try_from_instance_id(self.node) {
            node.bind_mut().resolve(&self, acknowledgement);
        }
    }
}

/// Lets a conversation continue after a blocking effect. Keep it until an animation ends, if you
/// need to. It works once, and does nothing if its conversation has moved on or if the effect wasn't
/// blocking.
#[derive(GodotClass)]
#[class(no_init, base=RefCounted)]
pub struct ReciteAck {
    base: Base<RefCounted>,
    pending: Option<Pending>,
}

#[godot_api]
impl IRefCounted for ReciteAck {}

#[godot_api]
impl ReciteAck {
    pub(crate) fn new(pending: Option<Pending>) -> Gd<Self> {
        Gd::from_init_fn(|base| Self { base, pending })
    }

    #[func(gd_self)]
    fn complete(this: Gd<Self>) {
        Self::send(this, Acknowledgement::Completed);
    }

    /// The conversation continues as it does after `complete`. To take another path, have the
    /// dialogue ask a condition.
    #[func(gd_self)]
    fn fail(this: Gd<Self>, reason: GString) {
        Self::send(this, Acknowledgement::Failed(reason));
    }

    // The conversation may run on to other handlers from here, so this object isn't borrowed.
    fn send(mut this: Gd<Self>, acknowledgement: Acknowledgement) {
        let pending = this.bind_mut().pending.take();
        if let Some(pending) = pending {
            pending.send(acknowledgement);
        }
    }
}

impl Drop for ReciteAck {
    fn drop(&mut self) {
        let Some(pending) = self.pending.take() else {
            return;
        };
        // Godot is still freeing whatever held this.
        let lost = Callable::from_fn("recite_acknowledgement_lost", move |_| {
            pending.clone().send(Acknowledgement::Lost);
        });
        lost.call_deferred(&[]);
    }
}
