use bevy_asset::AssetId;
use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;
use recite_adapter::{
    AdapterError, AdapterErrorKind, ReloadOutcome, RestoreOutcome, SessionDriver, StartRequest,
};
use recite_runtime::{DialogueSessionOptions, resume::ResumeOptions};

use super::request::{ReciteRequest, ReciteRestore, ReciteStart};
use crate::ReciteDialogueAsset;
use crate::asset::{AssetCache, CachedRevision, ReciteRevision};
use crate::context::SessionHost;
use crate::output::{OutputSequence, ReciteOutputValue};

/// One session and the compiled revision it plays, whether a resource or an entity holds it. Bevy
/// entity IDs and handles never enter its snapshots.
#[derive(Debug, Default)]
pub(super) struct SessionState {
    driver: SessionDriver,
    playing: Option<Playing>,
    next_sequence: OutputSequence,
}

#[derive(Debug)]
struct Playing {
    asset: AssetId<ReciteDialogueAsset>,
    revision: ReciteRevision,
    /// The latest revision a reload tried, so that each is tried once.
    offered: ReciteRevision,
    variant: Option<String>,
}

impl Playing {
    fn new(
        asset: AssetId<ReciteDialogueAsset>,
        revision: ReciteRevision,
        variant: Option<String>,
    ) -> Self {
        Self {
            asset,
            offered: revision.clone(),
            revision,
            variant,
        }
    }
}

impl SessionState {
    pub(super) fn has_active_session(&self) -> bool {
        self.driver.has_active_session()
    }

    pub(super) fn active_revision(&self) -> Option<&ReciteRevision> {
        self.playing.as_ref().map(|playing| &playing.revision)
    }

    pub(super) fn snapshot(&self) -> Result<Vec<u8>, AdapterError> {
        self.driver.snapshot()
    }

    /// Applies one request and numbers its output. `entity` is the session's, if it has one.
    pub(super) fn answer(
        &mut self,
        world: &World,
        entity: Option<Entity>,
        request: ReciteRequest,
    ) -> (OutputSequence, ReciteOutputValue) {
        let handle_id = request.handle_id();
        let value = self
            .apply(&SessionHost { world, entity }, request)
            .unwrap_or_else(|error| ReciteOutputValue::Error { error, handle_id });
        (self.number(), value)
    }

    /// Whether the session has yet to try its asset's current revision.
    pub(super) fn is_behind(&self, world: &World) -> bool {
        self.playing.as_ref().is_some_and(|playing| {
            world
                .resource::<AssetCache>()
                .get(playing.asset)
                .is_some_and(|current| current.revision != playing.offered)
        })
    }

    /// Moves the session onto its asset's current revision. `None` when it has nothing to report.
    pub(super) fn reload(
        &mut self,
        world: &World,
        entity: Option<Entity>,
    ) -> Option<(OutputSequence, ReciteOutputValue)> {
        let playing = self.playing.as_mut()?;
        let asset = playing.asset;
        let current = world.resource::<AssetCache>().get(asset)?;
        playing.offered = current.revision.clone();
        let host = SessionHost { world, entity };
        let resolution = host.resolution(playing.variant.as_deref());
        let outcome =
            self.driver
                .reload(&current.dialogue, &ResumeOptions::new(), &host, resolution);
        let value = match outcome {
            Ok(ReloadOutcome::Unchanged) => return None,
            Ok(ReloadOutcome::Reloaded { report, output }) => {
                playing.revision = current.revision.clone();
                ReciteOutputValue::Reloaded {
                    report,
                    events: output,
                }
            }
            Ok(ReloadOutcome::Fallback(fallback)) => ReciteOutputValue::ReloadFallback(fallback),
            Ok(_) => ReciteOutputValue::Error {
                error: AdapterError::with_detail(
                    AdapterErrorKind::StaleOrIncompatibleAsset,
                    "unsupported reload outcome",
                ),
                handle_id: Some(asset),
            },
            Err(error) => ReciteOutputValue::Error {
                error,
                handle_id: Some(asset),
            },
        };
        Some((self.number(), value))
    }

    fn number(&mut self) -> OutputSequence {
        let sequence = self.next_sequence;
        self.next_sequence.advance();
        sequence
    }

    fn apply(
        &mut self,
        host: &SessionHost<'_>,
        request: ReciteRequest,
    ) -> Result<ReciteOutputValue, AdapterError> {
        match request {
            ReciteRequest::Start(ReciteStart {
                asset,
                block_id,
                locale,
                variant,
            }) => {
                if self.driver.has_active_session() {
                    return Err(AdapterError::new(AdapterErrorKind::SessionAlreadyActive));
                }
                let current = current_asset(host.world, asset.id())?;
                let mut options = DialogueSessionOptions::new();
                if let Some(locale) = locale {
                    options = options.with_locale(locale);
                }
                let mut request = StartRequest::new(&current.dialogue);
                request.block_id = block_id.as_deref();
                request.options = options;
                let resolution = host.resolution(variant.as_deref());
                let events = self.driver.start(request, host, resolution)?;
                self.playing = Some(Playing::new(asset.id(), current.revision, variant));
                Ok(ReciteOutputValue::Dialogue(events))
            }
            ReciteRequest::SelectChoice(choice) => {
                let resolution = host.resolution(variant(self.playing.as_ref()));
                let events = self.driver.select_choice(choice, host, resolution)?;
                Ok(ReciteOutputValue::Dialogue(events))
            }
            ReciteRequest::RecheckPrompt => {
                let resolution = host.resolution(variant(self.playing.as_ref()));
                let events = self.driver.recheck_prompt(host, resolution)?;
                Ok(ReciteOutputValue::Dialogue(events))
            }
            ReciteRequest::AcknowledgeEffect { effect, ack } => {
                let resolution = host.resolution(variant(self.playing.as_ref()));
                let events = self
                    .driver
                    .acknowledge_effect(effect, ack, host, resolution)?;
                Ok(ReciteOutputValue::Dialogue(events))
            }
            ReciteRequest::Snapshot => Ok(ReciteOutputValue::Snapshot(self.driver.snapshot()?)),
            ReciteRequest::Restore(ReciteRestore {
                asset,
                snapshot,
                variant,
                options,
            }) => {
                if self.driver.has_active_session() {
                    return Err(AdapterError::new(AdapterErrorKind::SessionAlreadyActive));
                }
                let current = current_asset(host.world, asset.id())?;
                let resolution = host.resolution(variant.as_deref());
                match self.driver.restore(
                    &current.dialogue,
                    &snapshot,
                    &options,
                    host,
                    resolution,
                )? {
                    RestoreOutcome::Resumed { report, output } => {
                        self.playing = Some(Playing::new(asset.id(), current.revision, variant));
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
                self.driver.end_session()?;
                self.playing = None;
                Ok(ReciteOutputValue::Ended)
            }
        }
    }
}

fn variant(playing: Option<&Playing>) -> Option<&str> {
    playing?.variant.as_deref()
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
