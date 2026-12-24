//! Condition, availability reason and effect declarations.

use std::collections::{BTreeMap, BTreeSet};

use super::{ParameterDefinition, ProducerOrigin};
use crate::{AvailabilityReasonId, ast::EffectMode};

/// A declared condition function.
#[derive(Clone, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub struct ConditionDefinition {
    pub params: Vec<ParameterDefinition>,
    pub returns: ConditionReturnType,
    pub availability_reason: Option<ConditionAvailabilityReasonMapping>,
    /// What generated code calls it, instead of a name made from the schema's.
    pub code_name: Option<String>,
}

impl Default for ConditionDefinition {
    /// A boolean condition with no parameters, as a declaration without `returns` is.
    fn default() -> Self {
        Self {
            params: Vec::new(),
            returns: ConditionReturnType::Bool,
            availability_reason: None,
            code_name: None,
        }
    }
}

/// Supported condition return domains.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ConditionReturnType {
    Bool,
    Enum(String),
}

/// A schema-owned localisable template for unavailable-choice explanations.
#[derive(Clone, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub struct AvailabilityReasonDefinition {
    pub template: String,
    pub params: Vec<ParameterDefinition>,
    pub origin: Option<ProducerOrigin>,
}

impl AvailabilityReasonDefinition {
    #[must_use]
    pub fn new(template: impl Into<String>) -> Self {
        Self {
            template: template.into(),
            params: Vec::new(),
            origin: None,
        }
    }
}

/// Default availability reason mapping declared on a boolean condition.
#[derive(Clone, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub struct ConditionAvailabilityReasonMapping {
    pub reason: AvailabilityReasonId,
    pub args: BTreeMap<String, AvailabilityReasonArgBinding>,
}

impl ConditionAvailabilityReasonMapping {
    #[must_use]
    pub fn new(reason: AvailabilityReasonId) -> Self {
        Self {
            reason,
            args: BTreeMap::new(),
        }
    }
}

/// Binding from an availability reason parameter to a condition argument or literal.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum AvailabilityReasonArgBinding {
    ConditionParam(String),
    Literal(SchemaLiteralValue),
}

/// Eq-safe schema literal used in canonical schema-owned mappings.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum SchemaLiteralValue {
    String(String),
    Int(i64),
    Float(String),
    Bool(bool),
}

/// A declared effect request.
#[derive(Clone, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub struct EffectDefinition {
    pub modes: BTreeSet<EffectMode>,
    pub params: Vec<ParameterDefinition>,
    /// What generated code calls it, instead of a name made from the schema's.
    pub code_name: Option<String>,
}

impl EffectDefinition {
    #[must_use]
    pub fn new(modes: BTreeSet<EffectMode>) -> Self {
        Self {
            modes,
            params: Vec::new(),
            code_name: None,
        }
    }
}
