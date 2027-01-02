//! The game's handlers for the effects and conditions `recite schema bindings` writes types for.

use std::collections::{BTreeMap, BTreeSet};

use godot::builtin::{Callable, GString, PackedStringArray};
use godot::classes::Script;
use godot::prelude::*;
use recite_adapter::AdapterResult;
use recite_core::compiled::views::Arguments;
use recite_runtime::{ConditionArgument, DialogueArgument, DialogueEffectRequest};

use crate::adapter::ReciteDialogueAsset;
use crate::bindings::ReciteDialogueNode;
use crate::calls::CallType;
use crate::dialogue_resource::ReciteDialogueResource;
use crate::generated_type::{ConditionHandler, Handler};

#[derive(Default)]
pub(crate) struct Handlers {
    effects: BTreeMap<String, Handler>,
    /// Effects a listener on `output` handles by name.
    left: BTreeSet<String>,
    /// The conditions with a generated type. The driver holds every condition's callable.
    conditions: BTreeMap<String, CallType>,
    checked_assets: BTreeSet<String>,
}

impl Handlers {
    pub(crate) fn forget_condition(&mut self, name: &str) {
        self.conditions.remove(name);
    }

    pub(crate) fn check_again(&mut self, asset_id: &str) {
        self.checked_assets.remove(asset_id);
    }

    /// `None` when the effect isn't handled by type.
    pub(crate) fn prepare(
        &self,
        effect: &DialogueEffectRequest,
    ) -> Option<Result<(Callable, Variant), String>> {
        if self.effects.is_empty() || self.left.contains(&effect.function) {
            return None;
        }
        Some(match self.effects.get(&effect.function) {
            Some(handler) => handler.prepare(&effect.args),
            None => Err("it has no handler".to_owned()),
        })
    }
}

#[godot_api(secondary)]
impl ReciteDialogueNode {
    /// Carries out an effect with `handler`, which takes the effect's generated type and a
    /// `ReciteAck`. A blocking effect holds the conversation until the handler completes the
    /// `ReciteAck`.
    #[func]
    fn add_effect(&mut self, effect: Gd<Script>, handler: Callable) {
        match Handler::new(effect, "EFFECT", handler) {
            Some(handler) => {
                let name = handler.call.name.clone();
                self.handlers.effects.insert(name, handler);
            }
            None => godot_error!(
                "add_effect takes an effect type written by `recite schema bindings`, such as DialogueCalls.GiveItemEffect"
            ),
        }
    }

    /// Leaves an effect for a listener on `output` to handle by name.
    #[func]
    fn leave_effect(&mut self, name: GString) {
        self.handlers.left.insert(name.to_string());
    }

    /// Answers a condition with `handler`, which takes the condition's generated type and returns a
    /// `bool`, or a value of the enum the schema declares.
    #[func]
    fn add_condition(&mut self, condition: Gd<Script>, handler: Callable) {
        let Some(condition) = ConditionHandler::new(condition, handler) else {
            godot_error!(
                "add_condition takes a condition type written by `recite schema bindings`, such as DialogueCalls.HasItemCondition"
            );
            return;
        };
        let call = condition.handler.call.clone();
        self.driver
            .register_condition(call.name.clone(), move |query| condition.evaluate(query));
        self.handlers.conditions.insert(call.name.clone(), call);
    }

    /// The effects and conditions `asset` uses that have no handler, or that pass arguments the
    /// handler's type doesn't take. A test can check that this is empty.
    #[func]
    fn unhandled_calls(&self, asset: Gd<ReciteDialogueResource>) -> PackedStringArray {
        let problems = match asset.bind().cloned_asset() {
            Ok(asset) => self.problems(&asset),
            Err(error) => vec![error.to_string()],
        };
        problems.iter().map(GString::from).collect()
    }

    pub(crate) fn report_unhandled_calls(&mut self, asset: &ReciteDialogueAsset) {
        let asset_id = asset.asset_id().to_owned();
        if self.handlers.effects.is_empty() || !self.handlers.checked_assets.insert(asset_id) {
            return;
        }
        for problem in self.problems(asset) {
            godot_error!("{}: {problem}", asset.asset_id());
        }
    }

    fn problems(&self, asset: &ReciteDialogueAsset) -> Vec<String> {
        self.inspect_calls(asset)
            .unwrap_or_else(|error| vec![error.to_string()])
    }

    fn inspect_calls(&self, asset: &ReciteDialogueAsset) -> AdapterResult<Vec<String>> {
        let dialogue = asset.dialogue();
        let handlers = &self.handlers;
        let mut problems = BTreeSet::new();
        for effect in dialogue.effects().iter() {
            let effect = effect?;
            if handlers.left.contains(effect.function) {
                continue;
            }
            let handler = handlers.effects.get(effect.function);
            if let Some(problem) = problem(handler.map(|handler| &handler.call), effect.args)? {
                problems.insert(format!("effect `{}` {problem}", effect.function));
            }
        }
        for condition in dialogue.condition_calls()? {
            let call = handlers.conditions.get(condition.function);
            if call.is_none() && self.driver.has_condition(condition.function) {
                continue;
            }
            if let Some(problem) = problem(call, condition.args)? {
                problems.insert(format!("condition `{}` {problem}", condition.function));
            }
        }
        Ok(problems.into_iter().collect())
    }
}

fn problem(call: Option<&CallType>, arguments: Arguments<'_>) -> AdapterResult<Option<String>> {
    let Some(call) = call else {
        return Ok(Some("has no handler".to_owned()));
    };
    let arguments = arguments
        .iter()
        .map(|arg| Ok(DialogueArgument::from(ConditionArgument::from(arg?))))
        .collect::<AdapterResult<Vec<_>>>()?;
    Ok(call
        .read(&arguments)
        .err()
        .map(|problem| format!("doesn't match its type: {problem}")))
}
