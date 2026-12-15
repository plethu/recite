use bevy_asset::{AssetId, Handle};
use bevy_ecs::message::{Message, MessageCursor, Messages};
use bevy_ecs::resource::Resource;
use bevy_ecs::world::World;
use recite_adapter::{AdapterError, AdapterErrorKind, RestoreOutcome, SessionDriver, StartRequest};
use recite_core::{ChoiceId, EffectId, LocaleId};
use recite_runtime::{DialogueSessionOptions, EffectAck, LocaleResolution, resume::ResumeOptions};

use crate::ReciteDialogueAsset;
use crate::asset::{AssetCache, CachedRevision, ReciteRevision};
use crate::context::{ReciteCatalog, ReciteInterpolation, WorldContext};
use crate::output::{ReciteOutput, ReciteOutputValue};

/// Ordered commands for the single resource-owned session.
#[derive(Message, Clone, Debug)]
#[non_exhaustive]
pub enum ReciteRequest {
    Start(ReciteStart),
    SelectChoice(ChoiceId),
    /// Checks the waiting prompt's conditions again, for after the game changes state the prompt
    /// may depend on, and emits the prompt with the availability they give now.
    RecheckPrompt,
    AcknowledgeEffect {
        effect: EffectId,
        ack: EffectAck,
    },
    Snapshot,
    /// Emits [`ReciteOutputValue::Resumed`] or [`ReciteOutputValue::ResumeFallback`].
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

    fn handle_id(&self) -> Option<AssetId<ReciteDialogueAsset>> {
        match self {
            Self::Start(ReciteStart { asset, .. }) | Self::Restore(ReciteRestore { asset, .. }) => {
                Some(asset.id())
            }
            _ => None,
        }
    }
}

/// One Bevy resource owns one Recite session and its immutable compiled
/// revision. Bevy entity IDs and handles never enter runtime snapshots.
#[derive(Resource, Debug, Default)]
pub struct ReciteOwner {
    driver: SessionDriver,
    variant: Option<String>,
    active_revision: Option<ReciteRevision>,
    next_sequence: crate::OutputSequence,
}

impl ReciteOwner {
    #[must_use]
    pub fn has_active_session(&self) -> bool {
        self.driver.has_active_session()
    }

    #[must_use]
    pub fn active_revision(&self) -> Option<&ReciteRevision> {
        self.active_revision.as_ref()
    }
}

#[derive(Resource, Default)]
pub(crate) struct RequestCursor(MessageCursor<ReciteRequest>);

pub(crate) fn process_requests(world: &mut World) {
    let requests =
        world.resource_scope(|world, mut cursor: bevy_ecs::world::Mut<RequestCursor>| {
            cursor
                .0
                .read(world.resource::<Messages<ReciteRequest>>())
                .cloned()
                .collect::<Vec<_>>()
        });
    if requests.is_empty() {
        return;
    }
    world.resource_scope(|world, mut owner: bevy_ecs::world::Mut<ReciteOwner>| {
        for request in requests {
            let handle_id = request.handle_id();
            let value = match apply_request(world, &mut owner, request) {
                Ok(value) => value,
                Err(error) => ReciteOutputValue::Error { error, handle_id },
            };
            let sequence = owner.next_sequence;
            owner.next_sequence.advance();
            world.write_message(ReciteOutput { sequence, value });
        }
    });
}

fn apply_request(
    world: &World,
    owner: &mut ReciteOwner,
    request: ReciteRequest,
) -> Result<ReciteOutputValue, AdapterError> {
    match request {
        ReciteRequest::Start(ReciteStart {
            asset,
            block_id,
            locale,
            variant,
        }) => {
            if owner.driver.has_active_session() {
                return Err(AdapterError::new(AdapterErrorKind::SessionAlreadyActive));
            }
            let current = current_asset(world, asset.id())?;
            let mut options = DialogueSessionOptions::new();
            if let Some(locale) = locale {
                options = options.with_locale(locale);
            }
            let mut request = StartRequest::new(&current.dialogue);
            request.block_id = block_id.as_deref();
            request.options = options;
            let context = WorldContext { world };
            let resolution = resolution(world, variant.as_deref());
            let events = owner.driver.start(request, &context, resolution)?;
            owner.active_revision = Some(current.revision);
            owner.variant = variant;
            Ok(ReciteOutputValue::Dialogue(events))
        }
        ReciteRequest::SelectChoice(choice) => {
            let context = WorldContext { world };
            let resolution = resolution(world, owner.variant.as_deref());
            let events = owner.driver.select_choice(choice, &context, resolution)?;
            Ok(ReciteOutputValue::Dialogue(events))
        }
        ReciteRequest::RecheckPrompt => {
            let context = WorldContext { world };
            let resolution = resolution(world, owner.variant.as_deref());
            let events = owner.driver.recheck_prompt(&context, resolution)?;
            Ok(ReciteOutputValue::Dialogue(events))
        }
        ReciteRequest::AcknowledgeEffect { effect, ack } => {
            let context = WorldContext { world };
            let resolution = resolution(world, owner.variant.as_deref());
            let events = owner
                .driver
                .acknowledge_effect(effect, ack, &context, resolution)?;
            Ok(ReciteOutputValue::Dialogue(events))
        }
        ReciteRequest::Snapshot => Ok(ReciteOutputValue::Snapshot(owner.driver.snapshot()?)),
        ReciteRequest::Restore(ReciteRestore {
            asset,
            snapshot,
            variant,
            options,
        }) => {
            if owner.driver.has_active_session() {
                return Err(AdapterError::new(AdapterErrorKind::SessionAlreadyActive));
            }
            let current = current_asset(world, asset.id())?;
            let context = WorldContext { world };
            let resolution = resolution(world, variant.as_deref());
            match owner.driver.restore(
                &current.dialogue,
                &snapshot,
                &options,
                &context,
                resolution,
            )? {
                RestoreOutcome::Resumed { report, output } => {
                    owner.active_revision = Some(current.revision);
                    owner.variant = variant;
                    Ok(ReciteOutputValue::Resumed {
                        report,
                        events: output,
                    })
                }
                RestoreOutcome::Fallback(fallback) => {
                    Ok(ReciteOutputValue::ResumeFallback(fallback))
                }
                _ => Err(AdapterError::with_detail(
                    AdapterErrorKind::SaveLoadIncompatibility,
                    "unsupported restore outcome",
                )),
            }
        }
        ReciteRequest::End => {
            owner.driver.end_session()?;
            owner.active_revision = None;
            owner.variant = None;
            Ok(ReciteOutputValue::Ended)
        }
    }
}

fn current_asset(
    world: &World,
    id: AssetId<ReciteDialogueAsset>,
) -> Result<CachedRevision, AdapterError> {
    world
        .resource::<AssetCache>()
        .get(id)
        .cloned()
        .ok_or_else(|| {
            AdapterError::with_detail(
                AdapterErrorKind::AssetLoadOrDecode,
                format!("compiled asset handle {id:?} has no accepted revision"),
            )
        })
}

fn resolution<'a>(world: &'a World, variant: Option<&'a str>) -> LocaleResolution<'a> {
    let catalog = world.resource::<ReciteCatalog>();
    let values = world.resource::<ReciteInterpolation>();
    let mut resolution = LocaleResolution::new()
        .with_provider(&catalog.0)
        .with_values(&values.0);
    if let Some(variant) = variant {
        resolution = resolution.with_variant(variant);
    }
    resolution
}
