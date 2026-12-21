use std::collections::BTreeMap;

use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::resource::Resource;
use bevy_ecs::world::World;
use recite_adapter::ReciteDialogueCatalog;
use recite_core::ScalarValue;
use recite_runtime::{
    ConditionEvaluationError, ConditionEvaluationErrorKind, ConditionQuery, ConditionValue,
    DialogueContext, LocaleResolution,
    localisation::{InterpolationValueProvider, InterpolationValues, LocaleError},
};

type ConditionHandler = dyn for<'a> Fn(
        &World,
        Option<Entity>,
        ConditionQuery<'a>,
    ) -> Result<ConditionValue, ConditionEvaluationError>
    + Send
    + Sync;

/// Registered pure condition queries. Handlers may inspect `&World`, but must
/// not mutate game state, advance time, or rely on unordered iteration.
#[derive(Resource, Default)]
pub struct ReciteConditions {
    handlers: BTreeMap<String, Box<ConditionHandler>>,
}

impl ReciteConditions {
    pub fn register(
        &mut self,
        name: impl Into<String>,
        handler: impl for<'a> Fn(
            &World,
            ConditionQuery<'a>,
        ) -> Result<ConditionValue, ConditionEvaluationError>
        + Send
        + Sync
        + 'static,
    ) {
        self.register_with_session(name, move |world, _, query| handler(world, query));
    }

    /// Registers a handler whose answer depends on who is asking. It also receives the
    /// [`ReciteSession`](crate::ReciteSession) entity, or `None` for
    /// [`ReciteOwner`](crate::ReciteOwner)'s session. The session itself reads as idle while the
    /// handler runs.
    pub fn register_with_session(
        &mut self,
        name: impl Into<String>,
        handler: impl for<'a> Fn(
            &World,
            Option<Entity>,
            ConditionQuery<'a>,
        ) -> Result<ConditionValue, ConditionEvaluationError>
        + Send
        + Sync
        + 'static,
    ) {
        self.handlers.insert(name.into(), Box::new(handler));
    }

    pub fn unregister(&mut self, name: &str) {
        self.handlers.remove(name);
    }
}

/// What the world answers for one session: its conditions, translations and placeholder values.
pub(crate) struct SessionHost<'a> {
    pub(crate) world: &'a World,
    /// The session's entity, or `None` for the resource-owned session.
    pub(crate) entity: Option<Entity>,
}

impl SessionHost<'_> {
    pub(crate) fn resolution<'a>(&'a self, variant: Option<&'a str>) -> LocaleResolution<'a> {
        let resolution = LocaleResolution::new()
            .with_provider(&self.world.resource::<ReciteCatalog>().0)
            .with_values(self);
        match variant {
            Some(variant) => resolution.with_variant(variant),
            None => resolution,
        }
    }
}

impl InterpolationValueProvider for SessionHost<'_> {
    fn lookup_value(&self, name: &str) -> Result<Option<ScalarValue>, LocaleError> {
        let own = self
            .entity
            .and_then(|entity| self.world.get::<ReciteSessionInterpolation>(entity))
            .and_then(|values| values.0.get(name));
        let value = own.or_else(|| self.world.resource::<ReciteInterpolation>().0.get(name));
        Ok(value.cloned())
    }
}

impl DialogueContext for SessionHost<'_> {
    fn evaluate_condition(
        &self,
        query: ConditionQuery<'_>,
    ) -> Result<ConditionValue, ConditionEvaluationError> {
        let name = query.function();
        let registry = self.world.resource::<ReciteConditions>();
        let Some(handler) = registry.handlers.get(name) else {
            return Err(ConditionEvaluationError::with_kind(
                ConditionEvaluationErrorKind::MissingHandler,
                format!("no Bevy condition handler registered for `{name}`"),
            ));
        };
        handler(self.world, self.entity, query)
    }
}

/// Host-owned gettext catalogue. The owner borrows this resource for every
/// operation, so replacing it affects the next operation of an active session.
/// Session locale remains explicit in [`ReciteStart`](crate::ReciteStart).
#[derive(Resource, Default)]
pub struct ReciteCatalog(pub ReciteDialogueCatalog);

/// Caller-owned interpolation values, excluded from Recite session snapshots.
#[derive(Resource, Default)]
pub struct ReciteInterpolation(pub InterpolationValues);

/// Interpolation values for one [`ReciteSession`](crate::ReciteSession), on the same entity. A name
/// it lacks falls back to [`ReciteInterpolation`].
#[derive(Component, Default)]
pub struct ReciteSessionInterpolation(pub InterpolationValues);
