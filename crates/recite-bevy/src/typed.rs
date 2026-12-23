//! Effects and conditions as the game's own Rust types.

use recite_core::ast::EffectMode;
use recite_core::schema::{ParameterDefinition, SchemaTypeRef};
use recite_runtime::{ConditionValue, DialogueArgument};

use crate::schema::ReciteEnum;

mod argument;

pub use argument::{ReciteArgument, ReciteArgumentError};

/// A call dialogue makes to the game, with its arguments as fields. Derive [`ReciteEffect`] or
/// [`ReciteCondition`] instead of writing this by hand.
///
/// Dialogue passes arguments by position, in the order of the fields. Reordering two fields of the
/// same type changes what existing dialogue means.
pub trait ReciteCall: Sized + Send + Sync + 'static {
    const NAME: &'static str;

    fn parameters() -> Vec<ReciteParameter>;

    fn decode(arguments: &[DialogueArgument]) -> Result<Self, ReciteArgumentError>;
}

/// An effect dialogue can request.
///
/// ```
/// use recite_bevy::{ReciteEffect, ReciteSchema};
///
/// #[derive(ReciteEffect)]
/// #[recite(blocking)]
/// struct GrantItem {
///     item: String,
///     count: i64,
/// }
///
/// let mut schema = ReciteSchema::new();
/// schema.declare_effect::<GrantItem>()?;
/// assert!(schema.schema().effects.contains_key("grant_item"));
/// # Ok::<(), recite_bevy::SchemaRegistrationError>(())
/// ```
pub trait ReciteEffect: ReciteCall {
    const MODES: &'static [EffectMode];
}

/// A question dialogue can ask the game.
///
/// It answers `bool` unless `#[recite(returns = Mood)]` names an enum that derives
/// [`ReciteSymbols`].
pub trait ReciteCondition: ReciteCall {
    type Answer: ReciteAnswer;
}

/// What a condition can answer: `bool`, or an enum that derives [`ReciteSymbols`].
pub trait ReciteAnswer {
    /// The enum it answers with, or `None` for `bool`.
    const ENUM: Option<ReciteEnumValues>;

    fn into_value(self) -> ConditionValue;
}

impl ReciteAnswer for bool {
    const ENUM: Option<ReciteEnumValues> = None;

    fn into_value(self) -> ConditionValue {
        ConditionValue::Bool(self)
    }
}

/// A schema enum whose values are the variants of a Rust one.
pub trait ReciteSymbols: ReciteEnum + Sized {
    const VALUES: &'static [&'static str];

    fn value(&self) -> &'static str;

    fn from_value(value: &str) -> Option<Self>;
}

/// A schema enum's name and values.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ReciteEnumValues {
    pub name: &'static str,
    pub values: &'static [&'static str],
}

impl ReciteEnumValues {
    #[must_use]
    pub const fn of<T: ReciteSymbols>() -> Self {
        Self {
            name: T::NAME,
            values: T::VALUES,
        }
    }
}

/// One argument of a call.
#[derive(Clone, Debug, PartialEq)]
pub struct ReciteParameter {
    pub(crate) definition: ParameterDefinition,
    pub(crate) values: Option<ReciteEnumValues>,
}

impl ReciteParameter {
    #[must_use]
    pub fn of<T: ReciteArgument>(name: &str) -> Self {
        Self {
            definition: ParameterDefinition::new(name, T::schema_type()),
            values: T::ENUM,
        }
    }

    #[must_use]
    pub fn name(&self) -> &str {
        &self.definition.name
    }

    #[must_use]
    pub fn schema_type(&self) -> &SchemaTypeRef {
        &self.definition.type_ref
    }
}
