//! Finding the calls in a compiled asset that the game has no handler for.

use std::collections::BTreeMap;
use std::fmt;

use bevy_asset::{AssetId, Assets};
use bevy_ecs::message::MessageReader;
use bevy_ecs::system::Local;
use bevy_ecs::world::World;
use recite_adapter::{AdapterError, AdapterResult};
use recite_core::compiled::views::Arguments;
use recite_runtime::{ConditionArgument, DialogueArgument};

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
    inspect_calls(world, asset).unwrap_or_else(|error| {
        log::error!("{}: {error}", asset.dialogue().asset_id());
        Vec::new()
    })
}

fn inspect_calls(
    world: &World,
    asset: &ReciteDialogueAsset,
) -> AdapterResult<Vec<ReciteUnhandledCall>> {
    let dialogue = asset.dialogue().dialogue();
    let mut unhandled = Vec::new();
    let mut add = |call| {
        if !unhandled.contains(&call) {
            unhandled.push(call);
        }
    };
    let handlers = world.get_resource::<ReciteHandlers>();
    for effect in dialogue.effects().iter() {
        let effect = effect?;
        if handlers.is_some_and(|handlers| handlers.left.contains(effect.function)) {
            continue;
        }
        let handler = handlers.and_then(|handlers| handlers.effects.get(effect.function));
        let arguments = handler
            .map(|handler| owned(effect.args).map(|args| (handler.check)(&args)))
            .transpose()?;
        if let Some(arguments) = problem(arguments) {
            let name = effect.function.to_owned();
            add(ReciteUnhandledCall::Effect { name, arguments });
        }
    }
    let untyped = world.get_resource::<ReciteConditions>();
    for call in dialogue.condition_calls()? {
        let check = handlers.and_then(|handlers| handlers.conditions.get(call.function));
        let arguments = check
            .map(|check| owned(call.args).map(|args| check(&args)))
            .transpose()?;
        let has_untyped = untyped.is_some_and(|conditions| conditions.has(call.function));
        if arguments.is_none() && has_untyped {
            continue;
        }
        if let Some(arguments) = problem(arguments) {
            let name = call.function.to_owned();
            add(ReciteUnhandledCall::Condition { name, arguments });
        }
    }
    Ok(unhandled)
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

fn owned(arguments: Arguments<'_>) -> AdapterResult<Vec<DialogueArgument>> {
    arguments
        .iter()
        .map(|arg| {
            let arg = arg.map_err(AdapterError::from)?;
            Ok(ConditionArgument::from(arg).into())
        })
        .collect()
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
