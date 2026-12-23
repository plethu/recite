//! Handing what the dialogue does to signals and effect handlers, in order.

use std::collections::VecDeque;

use godot::builtin::{GString, VarArray, VarDictionary};
use godot::prelude::*;

use recite_runtime::{DialogueEffectRequest, DialogueEvent, EffectMode};

use crate::acknowledge::{Acknowledgement, Delivery, Pending, ReciteAck};
use crate::adapter::{AdapterResult, ReciteOutput};
use crate::binding_types::{ReciteOperationResult, ReciteOutputObject};
use crate::bindings::ReciteDialogueNode;
use crate::convert::{effect_dictionary, output_dictionary};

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
    data: VarDictionary,
    effects: Vec<DialogueEffectRequest>,
    /// Set for a blocking effect.
    delivery: Option<Delivery>,
}

impl Outbox {
    pub(crate) fn forget_delivery(&mut self) {
        self.awaited = None;
    }

    fn push(&mut self, output: &ReciteOutput, data: VarDictionary) {
        let (effects, delivery) = match output {
            DialogueEvent::Effect(effect) if effect.mode != EffectMode::Blocking => {
                (vec![effect.clone()], None)
            }
            DialogueEvent::Effect(effect) => {
                self.last_delivery = self.last_delivery.next();
                self.awaited = Some(self.last_delivery);
                (vec![effect.clone()], self.awaited)
            }
            DialogueEvent::End { deferred_effects } => (deferred_effects.clone(), None),
            _ => (Vec::new(), None),
        };
        self.waiting.push_back(Outgoing {
            data,
            effects,
            delivery,
        });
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

    pub(crate) fn emit_outputs(&mut self, outputs: Vec<ReciteOutput>) -> VarArray {
        if let Some(live) = &mut self.live {
            live.follow(&outputs);
        }
        self.outbox.forget_delivery();
        let mut result_outputs = VarArray::new();
        for output in outputs {
            let data = output_dictionary(&output);
            // Signal handlers may mutate nested payloads; the returned batch stays separate.
            self.outbox.push(&output, data.duplicate_deep());
            result_outputs.push(&data.to_variant());
        }
        self.drain_outputs();
        result_outputs
    }

    pub(crate) fn emit_reloaded(&mut self, outputs: &[ReciteOutput]) {
        let mut reloaded = VarArray::new();
        for output in outputs {
            reloaded.push(&output_dictionary(output).to_variant());
        }
        self.base_mut()
            .emit_signal("reloaded", &[reloaded.to_variant()]);
    }

    fn drain_outputs(&mut self) {
        if self.outbox.emitting {
            return;
        }
        self.outbox.emitting = true;
        while let Some(next) = self.outbox.waiting.pop_front() {
            let output = ReciteOutputObject::new(next.data);
            self.base_mut()
                .emit_signal("output", &[output.to_variant()]);
            for effect in next.effects {
                self.deliver(effect, next.delivery);
            }
        }
        self.outbox.emitting = false;
    }

    fn deliver(&mut self, effect: DialogueEffectRequest, delivery: Option<Delivery>) {
        let Some(prepared) = self.handlers.prepare(&effect) else {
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
                self.report_failed_effect(&effect, &reason);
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
