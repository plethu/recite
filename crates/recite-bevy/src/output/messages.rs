use bevy_asset::AssetId;
use bevy_ecs::{entity::Entity, message::Message, world::World};
use recite_adapter::AdapterError;
use recite_runtime::{
    DialogueChoice, DialogueEffectRequest, DialogueEvent, DialogueLine, resume::ResumeFallback,
};

use super::{OutputSequence, ReciteOutputValue};
use crate::ReciteDialogueAsset;

/// Zero-based position of an event in its ordered output batch.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct OutputPosition(usize);

impl OutputPosition {
    #[must_use]
    pub const fn get(self) -> usize {
        self.0
    }
}

/// A standalone dialogue line.
#[derive(Message, Debug)]
#[non_exhaustive]
pub struct ReciteLineMessage {
    /// None for the main conversation.
    pub session: Option<Entity>,
    pub sequence: OutputSequence,
    pub position: OutputPosition,
    pub line: DialogueLine,
}

/// A choice prompt, including its optional line.
#[derive(Message, Debug)]
#[non_exhaustive]
pub struct RecitePromptMessage {
    /// None for the main conversation.
    pub session: Option<Entity>,
    pub sequence: OutputSequence,
    pub position: OutputPosition,
    pub line: Option<DialogueLine>,
    pub choices: Vec<DialogueChoice>,
}

/// An immediate or blocking effect request. Registered handlers still receive effects as usual.
#[derive(Message, Debug)]
#[non_exhaustive]
pub struct ReciteEffectMessage {
    /// None for the main conversation.
    pub session: Option<Entity>,
    pub sequence: OutputSequence,
    pub position: OutputPosition,
    pub effect: DialogueEffectRequest,
}

/// The dialogue has reached its end and committed its deferred effects.
#[derive(Message, Debug)]
#[non_exhaustive]
pub struct ReciteEndingMessage {
    /// None for the main conversation.
    pub session: Option<Entity>,
    pub sequence: OutputSequence,
    pub position: OutputPosition,
    pub deferred_effects: Vec<DialogueEffectRequest>,
}

/// An error reported in an ordered output, including during debug hot reload.
#[derive(Message, Debug)]
#[non_exhaustive]
pub struct ReciteErrorMessage {
    /// None for the main conversation.
    pub session: Option<Entity>,
    pub sequence: OutputSequence,
    pub error: AdapterError,
    pub handle_id: Option<AssetId<ReciteDialogueAsset>>,
}

/// A saved conversation could not resume in the current revision.
#[derive(Message, Debug)]
#[non_exhaustive]
pub struct ReciteResumeFallbackMessage {
    /// None for the main conversation.
    pub session: Option<Entity>,
    pub sequence: OutputSequence,
    pub fallback: Box<ResumeFallback>,
}

pub(super) fn project(
    world: &mut World,
    session: Option<Entity>,
    sequence: OutputSequence,
    value: &ReciteOutputValue,
) {
    let events = match value {
        ReciteOutputValue::Dialogue(events) | ReciteOutputValue::Resumed { events, .. } => events,
        ReciteOutputValue::Error { error, handle_id } => {
            world.write_message(ReciteErrorMessage {
                session,
                sequence,
                error: error.clone(),
                handle_id: *handle_id,
            });
            return;
        }
        ReciteOutputValue::ResumeFallback(fallback) => {
            world.write_message(ReciteResumeFallbackMessage {
                session,
                sequence,
                fallback: fallback.clone(),
            });
            return;
        }
        ReciteOutputValue::Reloaded { .. }
        | ReciteOutputValue::ReloadFallback(_)
        | ReciteOutputValue::Snapshot(_)
        | ReciteOutputValue::Ended => return,
    };
    for (index, event) in events.iter().enumerate() {
        let position = OutputPosition(index);
        match event {
            DialogueEvent::Line(line) => {
                world.write_message(ReciteLineMessage {
                    session,
                    sequence,
                    position,
                    line: line.clone(),
                });
            }
            DialogueEvent::Prompt { line, choices } => {
                world.write_message(RecitePromptMessage {
                    session,
                    sequence,
                    position,
                    line: line.clone(),
                    choices: choices.clone(),
                });
            }
            DialogueEvent::Effect(effect) => {
                world.write_message(ReciteEffectMessage {
                    session,
                    sequence,
                    position,
                    effect: effect.clone(),
                });
            }
            DialogueEvent::End { deferred_effects } => {
                world.write_message(ReciteEndingMessage {
                    session,
                    sequence,
                    position,
                    deferred_effects: deferred_effects.clone(),
                });
            }
        }
    }
}
