//! Handing effects to their handlers.

use std::sync::Arc;

use bevy_ecs::entity::Entity;
use bevy_ecs::message::{Message, MessageCursor, Messages};
use bevy_ecs::system::Local;
use bevy_ecs::world::World;
use recite_core::ast::EffectMode;
use recite_runtime::{DialogueEffectRequest, DialogueEvent, EffectAck};

use super::{Conversation, ReciteAck, ReciteHandlers, UntypedCall};
use crate::output::{ReciteOutput, ReciteOutputValue, ReciteSessionOutput};
use crate::typed::ReciteArgumentError;

/// An effect that no handler carried out. A blocking one has been failed, so its conversation
/// continues.
#[derive(Message, Clone, Debug)]
#[non_exhaustive]
pub struct ReciteEffectFailed {
    /// The [`ReciteSession`](crate::ReciteSession)'s entity, or `None` for the main conversation.
    pub session: Option<Entity>,
    pub request: DialogueEffectRequest,
    pub problem: ReciteEffectProblem,
}

/// Why an effect wasn't carried out.
#[derive(Clone, Debug, PartialEq, thiserror::Error)]
#[non_exhaustive]
pub enum ReciteEffectProblem {
    #[error("it has no handler")]
    Unhandled,
    #[error(transparent)]
    Arguments(ReciteArgumentError),
    /// Bevy couldn't run the handler, for example because a resource it uses is missing.
    #[error("its handler didn't run: {0}")]
    Handler(String),
}

struct Requested {
    session: Option<Entity>,
    conversation: Conversation,
    request: DialogueEffectRequest,
}

/// Runs the handler of every effect requested since the last run, the main conversation's first.
pub(crate) fn deliver_effects(
    world: &mut World,
    mut owner: Local<MessageCursor<ReciteOutput>>,
    mut sessions: Local<MessageCursor<ReciteSessionOutput>>,
) {
    if !world.resource::<ReciteHandlers>().has_effects() {
        return;
    }
    let mut requested = Vec::new();
    for output in owner.read(world.resource::<Messages<ReciteOutput>>()) {
        collect(&mut requested, None, output.conversation, &output.value);
    }
    for output in sessions.read(world.resource::<Messages<ReciteSessionOutput>>()) {
        let session = Some(output.session);
        collect(&mut requested, session, output.conversation, &output.value);
    }
    for effect in requested {
        deliver(world, effect);
    }
}

fn collect(
    requested: &mut Vec<Requested>,
    session: Option<Entity>,
    conversation: Conversation,
    value: &ReciteOutputValue,
) {
    let (ReciteOutputValue::Dialogue(events) | ReciteOutputValue::Resumed { events, .. }) = value
    else {
        return;
    };
    let effects = events.iter().flat_map(|event| match event {
        DialogueEvent::Effect(request) => std::slice::from_ref(request),
        DialogueEvent::End { deferred_effects } => deferred_effects.as_slice(),
        _ => &[],
    });
    requested.extend(effects.map(|request| Requested {
        session,
        conversation,
        request: request.clone(),
    }));
}

fn deliver(world: &mut World, requested: Requested) {
    let Requested {
        session,
        conversation,
        request,
    } = requested;
    let handlers = world.resource::<ReciteHandlers>();
    if handlers.left.contains(&request.function) {
        return;
    }
    let ack = || match request.mode {
        EffectMode::Blocking => ReciteAck::blocking(request.id.clone(), session, conversation),
        EffectMode::Immediate | EffectMode::Deferred => ReciteAck::unneeded(),
    };
    let run = handlers
        .effects
        .get(&request.function)
        .map(|handler| Arc::clone(&handler.run));
    let outcome = match run {
        Some(run) => run(
            world,
            UntypedCall {
                arguments: request.args.clone(),
                mode: request.mode,
                session,
                ack: ack(),
            },
        ),
        None => Err(ReciteEffectProblem::Unhandled),
    };
    let Err(problem) = outcome else {
        return;
    };
    log::error!("the effect `{}` was skipped: {problem}", request.function);
    let reason = problem.to_string();
    if let Some(message) = ack().message(EffectAck::Failed { reason }) {
        world.write_message(message);
    }
    world.write_message(ReciteEffectFailed {
        session,
        request,
        problem,
    });
}
