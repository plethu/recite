use bevy_asset::AssetId;
use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;
use recite_adapter::{AdapterError, AdapterErrorKind, ReloadOutcome, ReloadRequest};
use recite_core::LineId;
use recite_runtime::DialogueEvent;

use super::SessionState;
use crate::ReciteDialogueAsset;
use crate::asset::{AssetCache, ReciteRevision};
use crate::context::SessionHost;
use crate::output::{OutputSequence, ReciteOutputValue};

/// What a session has to remember to be reloaded.
#[derive(Debug, Default)]
pub(super) struct Reloading {
    asset: Option<AssetId<ReciteDialogueAsset>>,
    /// The latest revision tried, so that each is tried once.
    offered: Option<ReciteRevision>,
    /// The latest batch's lines, or an earlier batch's if it had none.
    shown: Vec<LineId>,
}

impl Reloading {
    /// Follows one answered request. `started` is the asset it started or restored, if it did.
    pub(super) fn follow(
        &mut self,
        started: Option<AssetId<ReciteDialogueAsset>>,
        value: &ReciteOutputValue,
    ) {
        let events = match value {
            ReciteOutputValue::Dialogue(events) | ReciteOutputValue::Resumed { events, .. } => {
                events
            }
            ReciteOutputValue::Ended => {
                *self = Self::default();
                return;
            }
            _ => return,
        };
        if started.is_some() {
            *self = Self {
                asset: started,
                ..Self::default()
            };
        }
        let mut lines = events
            .iter()
            .filter_map(|event| match event {
                DialogueEvent::Line(line) => Some(line.id.clone()),
                _ => None,
            })
            .peekable();
        if lines.peek().is_some() {
            self.shown = lines.collect();
        }
    }
}

impl SessionState {
    /// Whether the session has yet to try its asset's current revision.
    pub(in crate::session) fn is_behind(&self, world: &World) -> bool {
        let tried = self
            .reloading
            .offered
            .as_ref()
            .or(self.active_revision.as_ref());
        self.reloading
            .asset
            .and_then(|asset| world.resource::<AssetCache>().get(asset))
            .is_some_and(|current| Some(&current.revision) != tried)
    }

    /// Continues the session using its asset's current revision. `None` when it has nothing to report.
    pub(in crate::session) fn reload(
        &mut self,
        world: &World,
        entity: Option<Entity>,
    ) -> Option<(OutputSequence, ReciteOutputValue)> {
        let asset = self.reloading.asset?;
        let current = world.resource::<AssetCache>().get(asset)?;
        self.reloading.offered = Some(current.revision.clone());
        let host = SessionHost { world, entity };
        let mut request = ReloadRequest::new(&current.dialogue);
        request.shown_lines = &self.reloading.shown;
        let resolution = host.resolution(self.variant.as_deref());
        let value = match self.driver.reload(request, &host, resolution) {
            Ok(ReloadOutcome::Unchanged) => return None,
            Ok(ReloadOutcome::Reloaded { report, output }) => {
                self.active_revision = Some(current.revision.clone());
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
}
