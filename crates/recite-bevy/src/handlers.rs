//! Handlers for typed effects and conditions.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use bevy_app::App;
use bevy_ecs::entity::Entity;
use bevy_ecs::resource::Resource;
use bevy_ecs::system::{In, IntoSystem};
use bevy_ecs::world::World;
use recite_core::ast::EffectMode;
use recite_runtime::{ConditionArgument, ConditionEvaluationError, DialogueArgument};

use crate::context::ReciteConditions;
use crate::typed::{ReciteAnswer, ReciteArgumentError, ReciteCall, ReciteCondition, ReciteEffect};

mod acknowledge;
mod check;
mod deliver;

pub use acknowledge::ReciteAck;
pub(crate) use acknowledge::{Acknowledgement, Conversation};
pub(crate) use check::check_assets;
pub use check::{ReciteUnhandledCall, unhandled_calls};
pub(crate) use deliver::deliver_effects;
pub use deliver::{ReciteEffectFailed, ReciteEffectProblem};

/// An effect for its handler to carry out.
#[derive(Debug)]
#[non_exhaustive]
pub struct ReciteEffectCall<T> {
    pub effect: T,
    pub mode: EffectMode,
    /// The [`ReciteSession`](crate::ReciteSession)'s entity, or `None` for the main conversation.
    pub session: Option<Entity>,
    /// A blocking effect holds the conversation until this is completed or failed. For the other
    /// modes it does nothing.
    pub ack: ReciteAck,
}

/// A condition for its handler to answer.
#[derive(Debug)]
#[non_exhaustive]
pub struct ReciteConditionCall<'w, C> {
    pub condition: C,
    pub world: &'w World,
    /// The [`ReciteSession`](crate::ReciteSession)'s entity, or `None` for the main conversation. That
    /// session reads as idle while the handler runs.
    pub session: Option<Entity>,
}

/// Adds typed handlers to an [`App`].
///
/// Once a game has added one, each dialogue asset is checked as it loads, and any effect or
/// condition it uses without a handler is logged as an error. [`unhandled_calls`] gives the same
/// list to a test.
pub trait ReciteAppExt {
    /// Runs `handler` for each `T` dialogue requests, in [`ReciteSet::Output`](crate::ReciteSet).
    ///
    /// ```
    /// use bevy_app::App;
    /// use bevy_ecs::prelude::*;
    /// use recite_bevy::{ReciteAppExt, ReciteEffect, ReciteEffectCall};
    ///
    /// #[derive(ReciteEffect)]
    /// #[recite(blocking)]
    /// struct GrantItem {
    ///     item: String,
    /// }
    ///
    /// #[derive(Resource, Default)]
    /// struct Inventory(Vec<String>);
    ///
    /// fn grant_item(
    ///     In(call): In<ReciteEffectCall<GrantItem>>,
    ///     mut inventory: ResMut<Inventory>,
    ///     mut commands: Commands,
    /// ) {
    ///     inventory.0.push(call.effect.item);
    ///     call.ack.complete(&mut commands);
    /// }
    ///
    /// App::new().init_resource::<Inventory>().add_recite_effect(grant_item);
    /// ```
    ///
    /// # Panics
    ///
    /// When an effect of that name already has a handler.
    fn add_recite_effect<T: ReciteEffect, M>(
        &mut self,
        handler: impl IntoSystem<In<ReciteEffectCall<T>>, (), M> + 'static,
    ) -> &mut Self;

    /// Answers each `C` dialogue asks. Handlers must not depend on unordered iteration.
    ///
    /// ```
    /// use bevy_app::App;
    /// use bevy_ecs::prelude::*;
    /// use recite_bevy::{ReciteAppExt, ReciteCondition, ReciteConditionCall};
    ///
    /// #[derive(ReciteCondition)]
    /// struct HasItem {
    ///     item: String,
    /// }
    ///
    /// #[derive(Resource, Default)]
    /// struct Inventory(Vec<String>);
    ///
    /// fn has_item(call: &ReciteConditionCall<HasItem>) -> bool {
    ///     call.world.resource::<Inventory>().0.contains(&call.condition.item)
    /// }
    ///
    /// App::new().init_resource::<Inventory>().add_recite_condition(has_item);
    /// ```
    ///
    /// # Panics
    ///
    /// When a condition of that name already has a typed handler.
    fn add_recite_condition<C: ReciteCondition>(
        &mut self,
        handler: impl Fn(&ReciteConditionCall<'_, C>) -> C::Answer + Send + Sync + 'static,
    ) -> &mut Self;

    /// Leaves the effect `name` to a system that reads [`ReciteOutput`](crate::ReciteOutput).
    /// Without this, an effect that has no typed handler is failed.
    fn leave_recite_effect(&mut self, name: impl Into<String>) -> &mut Self;
}

impl ReciteAppExt for App {
    fn add_recite_effect<T: ReciteEffect, M>(
        &mut self,
        handler: impl IntoSystem<In<ReciteEffectCall<T>>, (), M> + 'static,
    ) -> &mut Self {
        let world = self.world_mut();
        let system = world.register_system(handler);
        let run = move |world: &mut World, call: UntypedCall| {
            let effect = T::decode(&call.arguments).map_err(ReciteEffectProblem::Arguments)?;
            let call = ReciteEffectCall {
                effect,
                mode: call.mode,
                session: call.session,
                ack: call.ack,
            };
            world
                .run_system_with(system, call)
                .map_err(|error| ReciteEffectProblem::Handler(error.to_string()))
        };
        let handler = EffectHandler {
            check: check::<T>,
            run: Arc::new(run),
        };
        let mut handlers = world.get_resource_or_init::<ReciteHandlers>();
        let replaced = handlers.effects.insert(T::NAME.to_owned(), handler);
        assert!(
            replaced.is_none(),
            "the effect `{}` already has a handler",
            T::NAME
        );
        self
    }

    fn add_recite_condition<C: ReciteCondition>(
        &mut self,
        handler: impl Fn(&ReciteConditionCall<'_, C>) -> C::Answer + Send + Sync + 'static,
    ) -> &mut Self {
        let world = self.world_mut();
        let mut handlers = world.get_resource_or_init::<ReciteHandlers>();
        let replaced = handlers.conditions.insert(C::NAME.to_owned(), check::<C>);
        assert!(
            replaced.is_none(),
            "the condition `{}` already has a handler",
            C::NAME
        );
        world
            .get_resource_or_init::<ReciteConditions>()
            .register_with_session(C::NAME, move |world, session, query| {
                let arguments = query.arguments().into_iter().map(owned).collect::<Vec<_>>();
                let condition = C::decode(&arguments).map_err(|error| {
                    ConditionEvaluationError::new(format!("`{}`: {error}", C::NAME))
                })?;
                let call = ReciteConditionCall {
                    condition,
                    world,
                    session,
                };
                Ok(handler(&call).into_value())
            });
        self
    }

    fn leave_recite_effect(&mut self, name: impl Into<String>) -> &mut Self {
        self.world_mut()
            .get_resource_or_init::<ReciteHandlers>()
            .left
            .insert(name.into());
        self
    }
}

type Check = fn(&[DialogueArgument]) -> Result<(), ReciteArgumentError>;

fn check<T: ReciteCall>(arguments: &[DialogueArgument]) -> Result<(), ReciteArgumentError> {
    T::decode(arguments).map(|_| ())
}

fn owned(argument: ConditionArgument<'_>) -> DialogueArgument {
    match argument {
        ConditionArgument::Identifier(value) => DialogueArgument::Identifier(value.to_owned()),
        ConditionArgument::String(value) => DialogueArgument::String(value.to_owned()),
        ConditionArgument::Integer(value) => DialogueArgument::Integer(value),
        ConditionArgument::Float(value) => DialogueArgument::Float(value),
        ConditionArgument::Boolean(value) => DialogueArgument::Boolean(value),
    }
}

/// An effect before its arguments are read.
struct UntypedCall {
    arguments: Vec<DialogueArgument>,
    mode: EffectMode,
    session: Option<Entity>,
    ack: ReciteAck,
}

type RunEffect = dyn Fn(&mut World, UntypedCall) -> Result<(), ReciteEffectProblem> + Send + Sync;

struct EffectHandler {
    check: Check,
    /// Shared so that it can outlive the borrow of [`ReciteHandlers`] while it has the world.
    run: Arc<RunEffect>,
}

/// The game's typed handlers.
#[derive(Resource, Default)]
pub(crate) struct ReciteHandlers {
    effects: BTreeMap<String, EffectHandler>,
    conditions: BTreeMap<String, Check>,
    /// Effects the game reads from the output itself.
    left: BTreeSet<String>,
}

impl ReciteHandlers {
    /// Whether the game uses typed handlers for its effects.
    fn has_effects(&self) -> bool {
        !self.effects.is_empty()
    }
}
