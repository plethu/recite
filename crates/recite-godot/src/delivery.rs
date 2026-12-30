//! Handing what the dialogue does to signals and effect handlers, in order.

use std::collections::VecDeque;
use std::sync::Arc;

use godot::builtin::GString;
use godot::prelude::*;

use recite_runtime::{DialogueEffectRequest, DialogueEvent, EffectMode};

use crate::acknowledge::{Acknowledgement, Delivery, Pending, ReciteAck};
use crate::adapter::{AdapterResult, ReciteOutput};
use crate::binding_types::{ReciteOperationResult, ReciteOutputObject};
use crate::bindings::ReciteDialogueNode;
use crate::convert::{effect_dictionary, outputs_array};

/// Output waiting its turn. A listener that moves the dialogue on adds to the end.
#[derive(Default)]
pub(crate) struct Outbox {
    waiting: VecDeque<Outgoing>,
    emitting: bool,
    last_delivery: Delivery,
    /// The blocking effect that holds the conversation.
    awaited: Option<Delivery>,
}

struct Outgoing {
    output: Arc<ReciteOutput>,
    /// Set for a blocking effect.
    delivery: Option<Delivery>,
}

impl Outbox {
    pub(crate) fn forget_delivery(&mut self) {
        self.awaited = None;
    }

    fn push(&mut self, output: Arc<ReciteOutput>) {
        let delivery = match output.as_ref() {
            DialogueEvent::Effect(effect) if effect.mode == EffectMode::Blocking => {
                self.last_delivery = self.last_delivery.next();
                self.awaited = Some(self.last_delivery);
                self.awaited
            }
            _ => None,
        };
        self.waiting.push_back(Outgoing { output, delivery });
    }
}

impl ReciteDialogueNode {
    pub(crate) fn apply_driver_result(
        &mut self,
        result: AdapterResult<Vec<ReciteOutput>>,
    ) -> Gd<ReciteOperationResult> {
        match result {
            Ok(outputs) => ReciteOperationResult::success(self.emit_outputs(outputs)),
            Err(error) => self.emit_error_result(error),
        }
    }

    pub(crate) fn emit_outputs(&mut self, outputs: Vec<ReciteOutput>) -> Vec<Arc<ReciteOutput>> {
        if let Some(live) = &mut self.live {
            live.follow(&outputs);
        }
        self.outbox.forget_delivery();
        let outputs: Vec<_> = outputs.into_iter().map(Arc::new).collect();
        for output in &outputs {
            self.outbox.push(Arc::clone(output));
        }
        self.drain_outputs();
        outputs
    }

    pub(crate) fn emit_reloaded(&mut self, outputs: &[ReciteOutput]) {
        if self.base().has_connections("reloaded") {
            let reloaded = outputs_array(outputs);
            self.base_mut()
                .emit_signal("reloaded", &[reloaded.to_variant()]);
        }
    }

    fn drain_outputs(&mut self) {
        if self.outbox.emitting {
            return;
        }
        self.outbox.emitting = true;
        while let Some(next) = self.outbox.waiting.pop_front() {
            if self.base().has_connections("output") {
                let output = ReciteOutputObject::new(Arc::clone(&next.output));
                self.base_mut()
                    .emit_signal("output", &[output.to_variant()]);
            }
            match next.output.as_ref() {
                DialogueEvent::Effect(effect) => self.deliver(effect, next.delivery),
                DialogueEvent::End { deferred_effects } => {
                    for effect in deferred_effects {
                        self.deliver(effect, None);
                    }
                }
                _ => {}
            }
        }
        self.outbox.emitting = false;
    }

    fn deliver(&mut self, effect: &DialogueEffectRequest, delivery: Option<Delivery>) {
        let Some(prepared) = self.handlers.prepare(effect) else {
            return;
        };
        let pending = delivery.map(|delivery| Pending {
            node: self.base().instance_id(),
            effect: effect.clone(),
            delivery,
        });
        match prepared {
            Ok((handler, value)) => {
                let ack = ReciteAck::new(pending);
                // The handler may call this node.
                let _unborrowed = self.base_mut();
                handler.call(&[value, ack.to_variant()]);
            }
            Err(reason) => {
                self.report_failed_effect(effect, &reason);
                if let Some(pending) = pending {
                    let reason = GString::from(&reason);
                    self.resolve(&pending, Acknowledgement::Failed(reason));
                }
            }
        }
    }

    /// Does nothing when the conversation no longer waits for this delivery.
    pub(crate) fn resolve(&mut self, pending: &Pending, acknowledgement: Acknowledgement) {
        if self.outbox.awaited != Some(pending.delivery) {
            return;
        }
        let (succeeded, reason) = match acknowledgement {
            Acknowledgement::Completed => (true, None),
            Acknowledgement::Failed(reason) => (false, Some(reason.to_string())),
            Acknowledgement::Lost => {
                let reason = "its handler stopped without completing it";
                self.report_failed_effect(&pending.effect, reason);
                (false, Some(reason.to_owned()))
            }
        };
        // A listener for the failure may have moved the conversation on.
        if self.outbox.awaited != Some(pending.delivery) {
            return;
        }
        let id = pending.effect.id.as_str();
        let result = self
            .driver
            .acknowledge_effect(id, succeeded, reason.as_deref());
        self.apply_driver_result(result);
    }

    fn report_failed_effect(&mut self, effect: &DialogueEffectRequest, reason: &str) {
        godot_error!("The effect `{}` was skipped: {reason}", effect.function);
        let effect = effect_dictionary(effect).to_variant();
        self.base_mut()
            .emit_signal("effect_failed", &[effect, reason.to_variant()]);
    }
}
