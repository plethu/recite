use recite_core::compiled::{
    CompiledArgument,
    views::{
        ArgumentView, Arguments, DialogueReadError, MatchArmView, MatchPatternView, Rows,
        ScalarView,
    },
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
#[derive(Clone, Copy, Debug)]
pub struct ConditionQuery<'a> {
    function: &'a str,
    arguments: ConditionArguments<'a>,
    result: QueryResult<'a>,
}

#[derive(Clone, Copy, Debug)]
enum QueryResult<'a> {
    Bool,
    /// The arms of the `:case` match the value selects from.
    Enum(Rows<'a, MatchArmView<'a>>),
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

/// Borrowed condition arguments that preserve identifiers separately from strings.
#[derive(Clone, Copy, Debug)]
pub struct ConditionArguments<'a> {
    arguments: Arguments<'a>,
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
        (*self).into_iter()
    }
}

impl PartialEq for ConditionArguments<'_> {
    fn eq(&self, other: &Self) -> bool {
        self.iter().eq(other.iter())
    }
}

impl<'a> IntoIterator for ConditionArguments<'a> {
    type IntoIter = ConditionArgumentIter<'a>;
    type Item = ConditionArgument<'a>;

    fn into_iter(self) -> Self::IntoIter {
        ConditionArgumentIter {
            arguments: self.arguments,
            position: 0,
        }
    }
}

pub struct ConditionArgumentIter<'a> {
    arguments: Arguments<'a>,
    position: usize,
}

impl<'a> Iterator for ConditionArgumentIter<'a> {
    type Item = ConditionArgument<'a>;

    fn next(&mut self) -> Option<Self::Item> {
        if self.position == self.arguments.len() {
            return None;
        }
        let argument = query_row(self.arguments.get(self.position));
        self.position += 1;
        Some(argument.into())
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        let remaining = self.arguments.len() - self.position;
        (remaining, Some(remaining))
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
        Self::from(ArgumentView::from(argument))
    }
}

impl<'a> From<ArgumentView<'a>> for ConditionArgument<'a> {
    fn from(argument: ArgumentView<'a>) -> Self {
        match argument {
            ArgumentView::Identifier(value) => Self::Identifier(value),
            ArgumentView::Value(value) => value.into(),
        }
    }
}

impl<'a> From<ScalarView<'a>> for ConditionArgument<'a> {
    fn from(value: ScalarView<'a>) -> Self {
        match value {
            ScalarView::String(value) => Self::String(value),
            ScalarView::Integer(value) => Self::Integer(value),
            ScalarView::Float(value) => Self::Float(value),
            ScalarView::Boolean(value) => Self::Boolean(value),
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
