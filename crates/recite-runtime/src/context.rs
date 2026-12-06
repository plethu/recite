use recite_core::{
    ScalarValue,
    compiled::{CompiledArgument, CompiledMatchArm, CompiledMatchPattern},
};

use crate::DialogueArgument;

/// Caller-provided pure condition evaluation for runtime traversal.
///
/// Context implementations bridge Recite condition calls to host game state.
/// They should be deterministic queries: do not mutate game state, emit effects,
/// or depend on unordered host data.
///
/// # Example
///
/// ```
/// use recite_runtime::{
///     ConditionEvaluationError, ConditionQuery, ConditionValue, DialogueContext,
/// };
///
/// struct InventoryContext {
///     has_map: bool,
/// }
///
/// impl DialogueContext for InventoryContext {
///     fn evaluate_condition(
///         &self,
///         query: ConditionQuery<'_>,
///     ) -> Result<ConditionValue, ConditionEvaluationError> {
///         match query.function() {
///             "has_map" => Ok(ConditionValue::Bool(self.has_map)),
///             other => Err(ConditionEvaluationError::new(format!(
///                 "no condition handler registered for `{other}`",
///             ))),
///         }
///     }
/// }
///
/// let context = InventoryContext { has_map: true };
/// let _runtime_context: &dyn DialogueContext = &context;
/// ```
pub trait DialogueContext {
    fn evaluate_condition(
        &self,
        query: ConditionQuery<'_>,
    ) -> Result<ConditionValue, ConditionEvaluationError>;
}

impl<F> DialogueContext for F
where
    F: for<'a> Fn(ConditionQuery<'a>) -> Result<ConditionValue, ConditionEvaluationError>,
{
    fn evaluate_condition(
        &self,
        query: ConditionQuery<'_>,
    ) -> Result<ConditionValue, ConditionEvaluationError> {
        self(query)
    }
}

/// Empty context for assets that are not expected to evaluate conditions.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct EmptyDialogueContext;

impl DialogueContext for EmptyDialogueContext {
    fn evaluate_condition(
        &self,
        query: ConditionQuery<'_>,
    ) -> Result<ConditionValue, ConditionEvaluationError> {
        Err(ConditionEvaluationError::new(format!(
            "no condition handler registered for `{}`",
            query.function()
        )))
    }
}

/// Borrowed runtime-facing view of one condition call.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ConditionQuery<'a> {
    function: &'a str,
    arguments: ConditionArguments<'a>,
    result: QueryResult<'a>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum QueryResult<'a> {
    Bool,
    /// The arms of the `:case` match the answer selects from.
    Enum(&'a [CompiledMatchArm]),
}

impl<'a> ConditionQuery<'a> {
    pub(crate) fn boolean(function: &'a str, arguments: &'a [CompiledArgument]) -> Self {
        Self {
            function,
            arguments: ConditionArguments { arguments },
            result: QueryResult::Bool,
        }
    }

    pub(crate) fn enumeration(
        function: &'a str,
        arguments: &'a [CompiledArgument],
        arms: &'a [CompiledMatchArm],
    ) -> Self {
        Self {
            function,
            arguments: ConditionArguments { arguments },
            result: QueryResult::Enum(arms),
        }
    }

    #[must_use]
    pub fn function(&self) -> &'a str {
        self.function
    }

    #[must_use]
    pub fn arguments(&self) -> ConditionArguments<'a> {
        self.arguments
    }

    #[must_use]
    pub fn expected_type(&self) -> ConditionExpectedType {
        match self.result {
            QueryResult::Bool => ConditionExpectedType::Bool,
            QueryResult::Enum(_) => ConditionExpectedType::Enum,
        }
    }

    /// Variants the dialogue's `:case` arms name, in source order. Empty for a boolean query.
    pub fn enum_variants(&self) -> impl Iterator<Item = &'a str> + use<'a> {
        named_variants(self.arms())
    }

    /// Whether a `:case _` arm takes any variant [`Self::enum_variants`] does not name. False for
    /// a boolean query.
    #[must_use]
    pub fn accepts_other_variants(&self) -> bool {
        self.arms()
            .iter()
            .any(|arm| arm.pattern == CompiledMatchPattern::Wildcard)
    }

    fn arms(&self) -> &'a [CompiledMatchArm] {
        match self.result {
            QueryResult::Bool => &[],
            QueryResult::Enum(arms) => arms,
        }
    }
}

/// The variants a match's arms name, which is also what an unhandled answer is told it may use.
pub(crate) fn named_variants(arms: &[CompiledMatchArm]) -> impl Iterator<Item = &str> {
    arms.iter().filter_map(|arm| match &arm.pattern {
        CompiledMatchPattern::Variant(variant) => Some(variant.as_str()),
        CompiledMatchPattern::Wildcard => None,
    })
}

/// Runtime condition result requested from the host context.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ConditionValue {
    Bool(bool),
    EnumVariant(String),
}

impl ConditionValue {
    #[must_use]
    pub fn kind(&self) -> ConditionExpectedType {
        match self {
            Self::Bool(_) => ConditionExpectedType::Bool,
            Self::EnumVariant(_) => ConditionExpectedType::Enum,
        }
    }
}

/// Result kind expected by a runtime condition query.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ConditionExpectedType {
    Bool,
    Enum,
}

/// Borrowed condition arguments that preserve identifiers separately from strings.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ConditionArguments<'a> {
    arguments: &'a [CompiledArgument],
}

impl<'a> ConditionArguments<'a> {
    #[must_use]
    pub fn len(&self) -> usize {
        self.arguments.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.arguments.is_empty()
    }

    pub fn iter(&self) -> impl Iterator<Item = ConditionArgument<'a>> {
        self.arguments.iter().map(ConditionArgument::from)
    }
}

impl<'a> IntoIterator for ConditionArguments<'a> {
    type IntoIter = ConditionArgumentIter<'a>;
    type Item = ConditionArgument<'a>;

    fn into_iter(self) -> Self::IntoIter {
        ConditionArgumentIter {
            arguments: self.arguments.iter(),
        }
    }
}

pub struct ConditionArgumentIter<'a> {
    arguments: std::slice::Iter<'a, CompiledArgument>,
}

impl<'a> Iterator for ConditionArgumentIter<'a> {
    type Item = ConditionArgument<'a>;

    fn next(&mut self) -> Option<Self::Item> {
        self.arguments.next().map(ConditionArgument::from)
    }
}

/// One borrowed condition argument visible to the host context.
///
/// This is the borrowed view of [`DialogueArgument`]; tools also use it to
/// display effect and reason arguments without cloning them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ConditionArgument<'a> {
    Identifier(&'a str),
    String(&'a str),
    Integer(i64),
    Float(f64),
    Boolean(bool),
}

impl<'a> From<&'a DialogueArgument> for ConditionArgument<'a> {
    fn from(argument: &'a DialogueArgument) -> Self {
        match argument {
            DialogueArgument::Identifier(value) => Self::Identifier(value),
            DialogueArgument::String(value) => Self::String(value),
            DialogueArgument::Integer(value) => Self::Integer(*value),
            DialogueArgument::Float(value) => Self::Float(*value),
            DialogueArgument::Boolean(value) => Self::Boolean(*value),
        }
    }
}

impl From<ConditionArgument<'_>> for DialogueArgument {
    fn from(argument: ConditionArgument<'_>) -> Self {
        match argument {
            ConditionArgument::Identifier(value) => Self::Identifier(value.to_owned()),
            ConditionArgument::String(value) => Self::String(value.to_owned()),
            ConditionArgument::Integer(value) => Self::Integer(value),
            ConditionArgument::Float(value) => Self::Float(value),
            ConditionArgument::Boolean(value) => Self::Boolean(value),
        }
    }
}

impl<'a> From<&'a CompiledArgument> for ConditionArgument<'a> {
    fn from(argument: &'a CompiledArgument) -> Self {
        match argument {
            CompiledArgument::Identifier(value) => Self::Identifier(value),
            CompiledArgument::Value(ScalarValue::String(value)) => Self::String(value),
            CompiledArgument::Value(ScalarValue::Integer(value)) => Self::Integer(*value),
            CompiledArgument::Value(ScalarValue::Float(value)) => Self::Float(*value),
            CompiledArgument::Value(ScalarValue::Boolean(value)) => Self::Boolean(*value),
        }
    }
}

/// Error returned by the caller-provided condition context.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ConditionEvaluationError {
    kind: ConditionEvaluationErrorKind,
    reason: String,
}

/// Host-side condition failure category carried through runtime traversal.
#[non_exhaustive]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ConditionEvaluationErrorKind {
    MissingHandler,
    EvaluationFailed,
    InvalidResult,
}

impl ConditionEvaluationError {
    #[must_use]
    pub fn new(reason: impl Into<String>) -> Self {
        Self::with_kind(ConditionEvaluationErrorKind::EvaluationFailed, reason)
    }

    #[must_use]
    pub fn with_kind(kind: ConditionEvaluationErrorKind, reason: impl Into<String>) -> Self {
        Self {
            kind,
            reason: reason.into(),
        }
    }

    #[must_use]
    pub fn kind(&self) -> ConditionEvaluationErrorKind {
        self.kind
    }

    #[must_use]
    pub fn reason(&self) -> &str {
        &self.reason
    }
}

impl std::fmt::Display for ConditionEvaluationError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.reason)
    }
}

impl std::error::Error for ConditionEvaluationError {}
