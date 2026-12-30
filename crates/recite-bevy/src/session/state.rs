use bevy_asset::AssetId;
use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;
use recite_adapter::{
    AdapterError, AdapterErrorKind, RestoreOutcome, SessionDriver, StartRequest,
    scrollback::AcceptedChoice,
};
use recite_runtime::DialogueSessionOptions;

use super::request::{ReciteRequest, ReciteRestore, ReciteStart};
use crate::ReciteDialogueAsset;
use crate::asset::{AssetCache, CachedRevision, ReciteRevision};
use crate::context::SessionHost;
use crate::handlers::Conversation;
use crate::output::{OutputSequence, ReciteChoiceAccepted, ReciteOutputValue};

#[cfg(debug_assertions)]
mod reload;

/// One session and the compiled revision it plays, whether a resource or an entity holds it. Bevy
/// entity IDs and handles never enter its snapshots.
#[derive(Debug, Default)]
pub(super) struct SessionState {
    driver: SessionDriver,
    variant: Option<String>,
    active_revision: Option<ReciteRevision>,
    next_sequence: OutputSequence,
    conversation: Conversation,
    #[cfg(debug_assertions)]
    reloading: reload::Reloading,
}

impl SessionState {
    pub(super) fn has_active_session(&self) -> bool {
        self.driver.has_active_session()
    }

    pub(super) fn active_revision(&self) -> Option<&ReciteRevision> {
        self.active_revision.as_ref()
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
    ) -> (
        OutputSequence,
        ReciteOutputValue,
        Option<ReciteChoiceAccepted>,
    ) {
        let handle_id = request.handle_id();
        let mut accepted = None;
        let value = self
            .apply(&SessionHost { world, entity }, request, &mut accepted)
            .unwrap_or_else(|error| ReciteOutputValue::Error { error, handle_id });
        let started = handle_id.is_some()
            && matches!(
                value,
                ReciteOutputValue::Dialogue(_) | ReciteOutputValue::Resumed { .. }
            );
        if started || matches!(value, ReciteOutputValue::Ended) {
            self.conversation.advance();
        }
        #[cfg(debug_assertions)]
        self.reloading.follow(handle_id, &value);
        let sequence = self.number();
        (
            sequence,
            value,
            accepted.map(|accepted| ReciteChoiceAccepted {
                session: entity,
                sequence,
                accepted,
            }),
        )
    }

    pub(super) fn conversation(&self) -> Conversation {
        self.conversation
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
        accepted: &mut Option<AcceptedChoice>,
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
                self.active_revision = Some(current.revision);
                self.variant = variant;
                Ok(ReciteOutputValue::Dialogue(events))
            }
            ReciteRequest::SelectChoice(choice) => {
                let resolution = host.resolution(self.variant.as_deref());
                let events = self.driver.select_choice(choice, host, resolution)?;
                Ok(ReciteOutputValue::Dialogue(events))
            }
            ReciteRequest::SelectChoiceForScrollback(choice) => {
                let resolution = host.resolution(self.variant.as_deref());
                let (proof, events) = self
                    .driver
                    .select_choice_for_scrollback(choice, host, resolution)?;
                *accepted = Some(proof);
                Ok(ReciteOutputValue::Dialogue(events))
            }
            ReciteRequest::RecheckPrompt => {
                let resolution = host.resolution(self.variant.as_deref());
                let events = self.driver.recheck_prompt(host, resolution)?;
                Ok(ReciteOutputValue::Dialogue(events))
            }
            ReciteRequest::AcknowledgeEffect { effect, ack } => {
                let resolution = host.resolution(self.variant.as_deref());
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
                        self.active_revision = Some(current.revision);
                        self.variant = variant;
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
                self.active_revision = None;
                self.variant = None;
                Ok(ReciteOutputValue::Ended)
            }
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
