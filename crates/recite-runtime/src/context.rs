use std::fmt;

use recite_core::compiled::views::{
    Arguments, DialogueReadError, MatchArmView, MatchPatternView, Rows,
};

mod arguments;
pub use arguments::{ConditionArgument, ConditionArguments};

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
#[derive(Clone, Copy, Debug)]
pub struct ConditionQuery<'a> {
    function: &'a str,
    arguments: ConditionArguments<'a>,
    result: QueryResult<'a>,
}

#[derive(Clone, Copy)]
enum QueryResult<'a> {
    Bool,
    /// The arms of the `:case` match the value selects from.
    Enum(Rows<'a, MatchArmView<'a>>),
}

impl fmt::Debug for QueryResult<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Bool => f.write_str("Bool"),
            Self::Enum(arms) => f
                .debug_tuple("Enum")
                .field(&fmt::from_fn(|f| {
                    f.debug_list().entries(arms.iter().map(query_row)).finish()
                }))
                .finish(),
        }
    }
}

impl<'a> ConditionQuery<'a> {
    pub(crate) fn boolean(function: &'a str, arguments: Arguments<'a>) -> Self {
        Self {
            function,
            arguments: ConditionArguments { arguments },
            result: QueryResult::Bool,
        }
    }

    pub(crate) fn enumeration(
        function: &'a str,
        arguments: Arguments<'a>,
        arms: Rows<'a, MatchArmView<'a>>,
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
        self.arms().into_iter().flat_map(named_variants)
    }

    /// Whether a wildcard arm accepts variants this query does not name.
    #[must_use]
    pub fn accepts_other_variants(&self) -> bool {
        self.arms().is_some_and(|arms| {
            arms.iter()
                .any(|arm| matches!(query_row(arm).pattern, MatchPatternView::Wildcard))
        })
    }

    fn arms(&self) -> Option<Rows<'a, MatchArmView<'a>>> {
        match self.result {
            QueryResult::Bool => None,
            QueryResult::Enum(arms) => Some(arms),
        }
    }
}

impl<'a, 'b> PartialEq<ConditionQuery<'b>> for ConditionQuery<'a> {
    fn eq(&self, other: &ConditionQuery<'b>) -> bool {
        self.function == other.function
            && self.arguments == other.arguments
            && self.result == other.result
    }
}

impl<'a, 'b> PartialEq<QueryResult<'b>> for QueryResult<'a> {
    fn eq(&self, other: &QueryResult<'b>) -> bool {
        match (self, other) {
            (Self::Bool, QueryResult::Bool) => true,
            (Self::Enum(left), QueryResult::Enum(right)) => {
                left.len() == right.len()
                    && left.iter().zip(right.iter()).all(|(left, right)| {
                        let left = query_row(left);
                        let right = query_row(right);
                        left.pattern == right.pattern
                            && left.statements == right.statements
                            && left.source_map == right.source_map
                    })
            }
            _ => false,
        }
    }
}

pub(crate) fn named_variants<'a>(
    arms: Rows<'a, MatchArmView<'a>>,
) -> impl Iterator<Item = &'a str> {
    arms.iter().filter_map(|arm| match query_row(arm).pattern {
        MatchPatternView::Variant(variant) => Some(variant),
        MatchPatternView::Wildcard => None,
    })
}

// Queries are constructed only from checked ranges and decoded calls.
fn query_row<T>(row: Result<T, DialogueReadError>) -> T {
    match row {
        Ok(row) => row,
        Err(error) => unreachable!("invalid row in a checked condition query: {error}"),
    }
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
