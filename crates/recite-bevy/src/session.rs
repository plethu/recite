use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::message::{Message, MessageCursor, MessageRegistry, Messages};
use bevy_ecs::resource::Resource;
use bevy_ecs::world::{Mut, World};
use recite_adapter::AdapterError;

use crate::asset::ReciteRevision;
use crate::handlers::Acknowledgement;
use crate::output::{
    ReciteChoiceAccepted, ReciteOutput, ReciteSessionMissing, ReciteSessionOutput,
};

#[cfg(debug_assertions)]
mod reload;
mod request;
mod state;

#[cfg(debug_assertions)]
pub(crate) use reload::reload_sessions;
pub use request::{ReciteRequest, ReciteRestore, ReciteStart};
use state::SessionState;

/// The main conversation's session, driven by [`ReciteRequest`] messages.
#[derive(Resource, Debug, Default)]
pub struct ReciteOwner(SessionState);

impl ReciteOwner {
    #[must_use]
    pub fn has_active_session(&self) -> bool {
        self.0.has_active_session()
    }

    #[must_use]
    pub fn active_revision(&self) -> Option<&ReciteRevision> {
        self.0.active_revision()
    }
}

/// An extra session, such as a bark, driven by [`ReciteSessionRequest`] messages. Spawn it as a child
/// of its speaker to despawn it with them.
///
/// Send the first request with `Commands::write_message`: a `MessageWriter` could send it before the
/// entity exists.
#[derive(Component, Debug, Default)]
pub struct ReciteSession(SessionState);

impl ReciteSession {
    #[must_use]
    pub fn has_active_session(&self) -> bool {
        self.0.has_active_session()
    }

    #[must_use]
    pub fn active_revision(&self) -> Option<&ReciteRevision> {
        self.0.active_revision()
    }

    /// The bytes [`ReciteRequest::Snapshot`] emits. Store them under an ID of your own, since entity
    /// IDs change between runs.
    pub fn snapshot(&self) -> Result<Vec<u8>, AdapterError> {
        self.0.snapshot()
    }
}

/// A request for the [`ReciteSession`] on `session`. Two sessions can share effect IDs, so
/// acknowledge each effect on the session its output names.
#[derive(Message, Clone, Debug)]
#[non_exhaustive]
pub struct ReciteSessionRequest {
    pub session: Entity,
    pub request: ReciteRequest,
}

impl ReciteSessionRequest {
    #[must_use]
    pub fn new(session: Entity, request: ReciteRequest) -> Self {
        Self { session, request }
    }
}

#[derive(Resource, Default)]
pub(crate) struct RequestCursors {
    owner: MessageCursor<ReciteRequest>,
    sessions: MessageCursor<ReciteSessionRequest>,
    acknowledgements: MessageCursor<Acknowledgement>,
}

/// Applies the owner's requests, then every other session's, then acknowledgements from typed
/// handlers, each in the order they were sent.
pub(crate) fn process_requests(world: &mut World) {
    let (owner_requests, session_requests, acknowledgements) =
        world.resource_scope(|world, mut cursors: Mut<RequestCursors>| {
            (
                unread(world, &mut cursors.owner),
                unread(world, &mut cursors.sessions),
                unread(world, &mut cursors.acknowledgements),
            )
        });
    if !owner_requests.is_empty() {
        world.resource_scope(|world, mut owner: Mut<ReciteOwner>| {
            for request in owner_requests {
                answer_owner(world, &mut owner.0, request);
            }
        });
    }
    for request in session_requests {
        answer_session(world, request);
    }
    for acknowledgement in acknowledgements {
        acknowledge(world, acknowledgement);
    }
}

fn answer_owner(world: &mut World, owner: &mut SessionState, request: ReciteRequest) {
    let (sequence, value, accepted) = owner.answer(world, None, request);
    world.write_message(ReciteOutput {
        sequence,
        value,
        conversation: owner.conversation(),
    });
    if let Some(accepted) = accepted {
        send_accepted(world, accepted);
    }
}

fn send_accepted(world: &mut World, accepted: ReciteChoiceAccepted) {
    if !world.contains_resource::<Messages<ReciteChoiceAccepted>>() {
        MessageRegistry::register_message::<ReciteChoiceAccepted>(world);
    }
    world.write_message(accepted);
}

/// Does nothing when the effect's conversation is over.
fn acknowledge(world: &mut World, acknowledgement: Acknowledgement) {
    let Acknowledgement {
        session,
        conversation,
        effect,
        ack,
    } = acknowledgement;
    let state = match session {
        Some(session) => world
            .get::<ReciteSession>(session)
            .map(|session| &session.0),
        None => Some(&world.resource::<ReciteOwner>().0),
    };
    if state.is_none_or(|state| state.conversation() != conversation) {
        return;
    }
    let request = ReciteRequest::AcknowledgeEffect { effect, ack };
    match session {
        Some(session) => answer_session(world, ReciteSessionRequest { session, request }),
        None => world.resource_scope(|world, mut owner: Mut<ReciteOwner>| {
            answer_owner(world, &mut owner.0, request);
        }),
    }
}

fn unread<M: Message + Clone>(world: &World, cursor: &mut MessageCursor<M>) -> Vec<M> {
    cursor
        .read(world.resource::<Messages<M>>())
        .cloned()
        .collect()
}

/// A session's state out of its component, so that condition handlers can read the whole world.
/// Dropping it puts the state back, even when a handler panics.
struct Detached<'w> {
    world: &'w mut World,
    session: Entity,
    state: SessionState,
}

impl<'w> Detached<'w> {
    /// `None` when `session` has no [`ReciteSession`].
    fn take(world: &'w mut World, session: Entity) -> Option<Self> {
        let state = std::mem::take(&mut world.get_mut::<ReciteSession>(session)?.0);
        Some(Self {
            world,
            session,
            state,
        })
    }
}

impl Drop for Detached<'_> {
    fn drop(&mut self) {
        if let Some(mut component) = self.world.get_mut::<ReciteSession>(self.session) {
            component.0 = std::mem::take(&mut self.state);
        }
    }
}

fn answer_session(world: &mut World, request: ReciteSessionRequest) {
    let ReciteSessionRequest { session, request } = request;
    let Some(mut detached) = Detached::take(world, session) else {
        world.write_message(ReciteSessionMissing { session, request });
        return;
    };
    let (sequence, value, accepted) = detached
        .state
        .answer(detached.world, Some(session), request);
    let conversation = detached.state.conversation();
    drop(detached);
    world.write_message(ReciteSessionOutput {
        session,
        sequence,
        value,
        conversation,
    });
    if let Some(accepted) = accepted {
        send_accepted(world, accepted);
    }
}
