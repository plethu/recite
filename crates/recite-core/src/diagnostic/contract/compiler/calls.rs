//! Argument shapes shared by condition and effect call diagnostics.
use super::super::{DiagnosticArgumentSpec, DiagnosticArgumentType};

pub(super) const FUNCTION: &[DiagnosticArgumentSpec] = &[DiagnosticArgumentSpec::new(
    "function",
    DiagnosticArgumentType::String,
)];
pub(super) const ARITY: &[DiagnosticArgumentSpec] = &[
    DiagnosticArgumentSpec::new("function", DiagnosticArgumentType::String),
    DiagnosticArgumentSpec::new("expected", DiagnosticArgumentType::Integer),
    DiagnosticArgumentSpec::new("actual", DiagnosticArgumentType::Integer),
];
pub(super) const ARGUMENT_TYPE: &[DiagnosticArgumentSpec] = &[
    DiagnosticArgumentSpec::new("function", DiagnosticArgumentType::String),
    DiagnosticArgumentSpec::new("index", DiagnosticArgumentType::Integer),
    DiagnosticArgumentSpec::new("expected", DiagnosticArgumentType::String),
    DiagnosticArgumentSpec::new("actual", DiagnosticArgumentType::String),
];
pub(super) const INVALID_VALUE: &[DiagnosticArgumentSpec] = &[
    DiagnosticArgumentSpec::new("function", DiagnosticArgumentType::String),
    DiagnosticArgumentSpec::new("index", DiagnosticArgumentType::Integer),
    DiagnosticArgumentSpec::new("expected", DiagnosticArgumentType::String),
    DiagnosticArgumentSpec::new("value", DiagnosticArgumentType::String),
];
