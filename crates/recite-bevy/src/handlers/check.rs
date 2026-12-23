//! Finding the calls in a compiled asset that the game has no handler for.

use std::collections::BTreeMap;
use std::fmt;

use bevy_asset::{AssetId, Assets};
use bevy_ecs::message::MessageReader;
use bevy_ecs::system::Local;
use bevy_ecs::world::World;
use recite_core::compiled::{
    CompiledArgument, CompiledConditionCall, CompiledConditionExpression, CompiledDialoguePayload,
    CompiledStatementKind,
};
use recite_runtime::DialogueArgument;

use super::ReciteHandlers;
use crate::asset::{ReciteAssetImport, ReciteAssetStatus, ReciteDialogueAsset, ReciteRevision};
use crate::context::ReciteConditions;
use crate::typed::ReciteArgumentError;

/// An effect or condition that dialogue uses and the game can't handle.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum ReciteUnhandledCall {
    Effect {
        name: String,
        /// How its arguments don't fit the handler's type, or `None` when there is no handler.
        arguments: Option<ReciteArgumentError>,
    },
    Condition {
        name: String,
        /// How its arguments don't fit the handler's type, or `None` when there is no handler.
        arguments: Option<ReciteArgumentError>,
    },
}

impl fmt::Display for ReciteUnhandledCall {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (kind, name, arguments) = match self {
            Self::Effect { name, arguments } => ("effect", name, arguments),
            Self::Condition { name, arguments } => ("condition", name, arguments),
        };
        match arguments {
            Some(error) => write!(formatter, "{kind} `{name}`: {error}"),
            None => write!(formatter, "{kind} `{name}` has no handler"),
        }
    }
}

/// The effects and conditions `asset` uses that the game can't handle, each problem once.
///
/// Effects that the game reads from [`ReciteOutput`](crate::ReciteOutput) are listed too, unless
/// [`leave_recite_effect`](super::ReciteAppExt::leave_recite_effect) names them.
#[must_use]
pub fn unhandled_calls(world: &World, asset: &ReciteDialogueAsset) -> Vec<ReciteUnhandledCall> {
    let payload: &CompiledDialoguePayload = asset.dialogue().dialogue();
    let mut unhandled = Vec::new();
    let mut add = |call| {
        if !unhandled.contains(&call) {
            unhandled.push(call);
        }
    };
    let handlers = world.get_resource::<ReciteHandlers>();
    for effect in &payload.effects {
        if handlers.is_some_and(|handlers| handlers.left.contains(&effect.function)) {
            continue;
        }
        let handler = handlers.and_then(|handlers| handlers.effects.get(&effect.function));
        let arguments = handler.map(|handler| (handler.check)(&owned(&effect.args)));
        if let Some(arguments) = problem(arguments) {
            let name = effect.function.clone();
            add(ReciteUnhandledCall::Effect { name, arguments });
        }
    }
    let untyped = world.get_resource::<ReciteConditions>();
    for call in condition_calls(payload) {
        let check = handlers.and_then(|handlers| handlers.conditions.get(&call.function));
        let arguments = check.map(|check| check(&owned(&call.args)));
        let has_untyped = untyped.is_some_and(|conditions| conditions.has(&call.function));
        if arguments.is_none() && has_untyped {
            continue;
        }
        if let Some(arguments) = problem(arguments) {
            let name = call.function.clone();
            add(ReciteUnhandledCall::Condition { name, arguments });
        }
    }
    unhandled
}

/// `None` when the call is handled.
fn problem(
    checked: Option<Result<(), ReciteArgumentError>>,
) -> Option<Option<ReciteArgumentError>> {
    match checked {
        Some(Ok(())) => None,
        Some(Err(error)) => Some(Some(error)),
        None => Some(None),
    }
}

fn owned(arguments: &[CompiledArgument]) -> Vec<DialogueArgument> {
    arguments.iter().map(DialogueArgument::from).collect()
}

fn condition_calls(payload: &CompiledDialoguePayload) -> Vec<&CompiledConditionCall> {
    let mut calls = Vec::new();
    let mut pending = Vec::new();
    for statement in &payload.statements {
        match &statement.kind {
            CompiledStatementKind::If { condition, .. } => pending.push(condition),
            CompiledStatementKind::Match { scrutinee, .. } => calls.push(scrutinee),
            _ => {}
        }
    }
    let requirements = payload
        .choices
        .iter()
        .filter_map(|choice| choice.availability_requirement.as_ref());
    pending.extend(requirements);
    while let Some(condition) = pending.pop() {
        match condition {
            CompiledConditionExpression::Call(call) => calls.push(call),
            CompiledConditionExpression::And(parts) | CompiledConditionExpression::Or(parts) => {
                pending.extend(parts);
            }
            CompiledConditionExpression::Not(inner) => pending.push(inner),
        }
    }
    calls.sort_by(|left, right| left.function.cmp(&right.function));
    calls
}

type Checked = BTreeMap<AssetId<ReciteDialogueAsset>, ReciteRevision>;

/// Logs what each newly accepted revision uses and the game can't handle.
pub(crate) fn check_assets(
    world: &World,
    mut statuses: MessageReader<ReciteAssetStatus>,
    mut checked: Local<Checked>,
) {
    let handlers = world.resource::<ReciteHandlers>();
    if handlers.effects.is_empty() && handlers.conditions.is_empty() {
        return;
    }
    let assets = world.resource::<Assets<ReciteDialogueAsset>>();
    for status in statuses.read() {
        let ReciteAssetImport::Accepted { revision } = &status.import else {
            continue;
        };
        if checked.get(&status.handle_id) == Some(revision) {
            continue;
        }
        checked.insert(status.handle_id, revision.clone());
        let Some(asset) = assets.get(status.handle_id) else {
            continue;
        };
        for call in unhandled_calls(world, asset) {
            log::error!("{}: {call}", revision.asset_id);
        }
    }
}
