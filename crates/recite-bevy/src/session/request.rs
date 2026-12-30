use bevy_asset::{AssetId, Handle};
use bevy_ecs::message::Message;
use recite_core::{ChoiceId, EffectId, LocaleId};
use recite_runtime::{EffectAck, resume::ResumeOptions};

use crate::ReciteDialogueAsset;

/// Ordered commands for the main conversation's session, or for another in a
/// [`ReciteSessionRequest`](crate::ReciteSessionRequest).
#[derive(Message, Clone, Debug)]
#[non_exhaustive]
pub enum ReciteRequest {
    Start(ReciteStart),
    SelectChoice(ChoiceId),
    /// Selects normally and, on success, also sends a
    /// [`ReciteChoiceAccepted`](crate::ReciteChoiceAccepted) for scrollback.
    SelectChoiceForScrollback(ChoiceId),
    /// Checks the waiting prompt's conditions again, for after the game changes state the prompt
    /// may depend on, and emits the prompt with the availability they give now.
    RecheckPrompt,
    AcknowledgeEffect {
        effect: EffectId,
        ack: EffectAck,
    },
    Snapshot,
    /// Emits [`Resumed`](crate::ReciteOutputValue::Resumed) or
    /// [`ResumeFallback`](crate::ReciteOutputValue::ResumeFallback).
    Restore(ReciteRestore),
    End,
}

/// Starts a dialogue asset.
#[derive(Clone, Debug)]
#[non_exhaustive]
pub struct ReciteStart {
    pub asset: Handle<ReciteDialogueAsset>,
    pub block_id: Option<String>,
    pub locale: Option<LocaleId>,
    pub variant: Option<String>,
}

impl ReciteStart {
    /// Starts `asset` at its default block, with no locale or variant override.
    #[must_use]
    pub fn new(asset: Handle<ReciteDialogueAsset>) -> Self {
        Self {
            asset,
            block_id: None,
            locale: None,
            variant: None,
        }
    }
}

/// Restores a save against the asset's current revision, which may be a patched revision of the
/// one it was saved against.
#[derive(Clone, Debug)]
#[non_exhaustive]
pub struct ReciteRestore {
    pub asset: Handle<ReciteDialogueAsset>,
    pub snapshot: Vec<u8>,
    pub variant: Option<String>,
    pub options: ResumeOptions,
}

impl ReciteRestore {
    /// Restores `snapshot` with no variant override and the default resume options.
    #[must_use]
    pub fn new(asset: Handle<ReciteDialogueAsset>, snapshot: Vec<u8>) -> Self {
        Self {
            asset,
            snapshot,
            variant: None,
            options: ResumeOptions::default(),
        }
    }
}

impl ReciteRequest {
    /// Starts `asset` at its default block, with no locale or variant override.
    #[must_use]
    pub fn start(asset: Handle<ReciteDialogueAsset>) -> Self {
        Self::Start(ReciteStart::new(asset))
    }

    pub(super) fn handle_id(&self) -> Option<AssetId<ReciteDialogueAsset>> {
        match self {
            Self::Start(ReciteStart { asset, .. }) | Self::Restore(ReciteRestore { asset, .. }) => {
                Some(asset.id())
            }
            _ => None,
        }
    }
}
