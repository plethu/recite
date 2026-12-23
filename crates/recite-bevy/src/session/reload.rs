//! Continue running sessions using their reloaded assets.

use bevy_ecs::change_detection::{DetectChanges, Tick};
use bevy_ecs::entity::Entity;
use bevy_ecs::system::Local;
use bevy_ecs::world::{Mut, World};

use super::{Detached, ReciteOwner, ReciteSession};
use crate::asset::AssetCache;
use crate::output::{ReciteOutput, ReciteSessionOutput};

/// Offers newly accepted revisions to the sessions that play them. It watches the cache instead of
/// reading import messages, which expire while a game has this system paused.
pub(crate) fn reload_sessions(world: &mut World, mut seen: Local<Option<Tick>>) {
    let changed = Some(world.resource_ref::<AssetCache>().last_changed());
    if *seen == changed {
        return;
    }
    *seen = changed;
    if world.resource::<ReciteOwner>().0.is_behind(world) {
        world.resource_scope(|world, mut owner: Mut<ReciteOwner>| {
            if let Some((sequence, value)) = owner.0.reload(world, None) {
                world.write_message(ReciteOutput {
                    sequence,
                    value,
                    conversation: owner.0.conversation(),
                });
            }
        });
    }
    let behind: Vec<Entity> = world
        .query::<(Entity, &ReciteSession)>()
        .iter(world)
        .filter(|(_, session)| session.0.is_behind(world))
        .map(|(entity, _)| entity)
        .collect();
    for session in behind {
        let Some(mut detached) = Detached::take(world, session) else {
            continue;
        };
        let output = detached.state.reload(detached.world, Some(session));
        let conversation = detached.state.conversation();
        drop(detached);
        if let Some((sequence, value)) = output {
            world.write_message(ReciteSessionOutput {
                session,
                sequence,
                value,
                conversation,
            });
        }
    }
}
