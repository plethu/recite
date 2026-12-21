use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::message::{Message, MessageCursor, Messages};
use bevy_ecs::resource::Resource;
use bevy_ecs::world::{Mut, World};
use recite_adapter::AdapterError;

use crate::asset::ReciteRevision;
use crate::output::{ReciteOutput, ReciteSessionMissing, ReciteSessionOutput};

mod request;
mod state;

pub use request::{ReciteRequest, ReciteRestore, ReciteStart};
use state::SessionState;

/// The session that plain [`ReciteRequest`] messages drive, for a game with one conversation at a
/// time. For more, spawn a [`ReciteSession`] for each.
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

/// A session of its own, for dialogue that runs alongside the main conversation, such as barks.
///
/// Spawn it on its own entity, then send it a [`ReciteSessionRequest`]. Make it a child of whoever
/// speaks and it despawns with them; on the speaker's own entity it would limit them to one.
///
/// Send the first request with `Commands::write_message`, from the system that spawns the session.
/// One sent with a `MessageWriter` can arrive before the entity exists.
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

    /// The bytes [`ReciteRequest::Snapshot`] emits, for a system that saves every session at once.
    /// Entity IDs change between runs, so store each snapshot under an ID the game owns.
    pub fn snapshot(&self) -> Result<Vec<u8>, AdapterError> {
        self.0.snapshot()
    }
}

/// A request for the [`ReciteSession`] on `session`.
///
/// Effect IDs are unique only within a session, so two sessions playing the same dialogue emit the
/// same ones. Acknowledge an effect on the session its output names.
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
}

/// Applies the owner's requests, then every other session's, each in the order they were sent.
pub(crate) fn process_requests(world: &mut World) {
    let (owner_requests, session_requests) =
        world.resource_scope(|world, mut cursors: Mut<RequestCursors>| {
            (
                unread(world, &mut cursors.owner),
                unread(world, &mut cursors.sessions),
            )
        });
    if !owner_requests.is_empty() {
        world.resource_scope(|world, mut owner: Mut<ReciteOwner>| {
            for request in owner_requests {
                let (sequence, value) = owner.0.answer(world, None, request);
                world.write_message(ReciteOutput { sequence, value });
            }
        });
    }
    for request in session_requests {
        answer_session(world, request);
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
    let (sequence, value) = detached
        .state
        .answer(detached.world, Some(session), request);
    drop(detached);
    world.write_message(ReciteSessionOutput {
        session,
        sequence,
        value,
    });
}
