//! Condition, availability reason and effect declarations.

use std::collections::{BTreeMap, BTreeSet};

use super::{ParameterDefinition, ProducerOrigin};
use crate::{AvailabilityReasonId, ast::EffectMode};

/// A declared condition function.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ConditionDefinition {
    pub params: Vec<ParameterDefinition>,
    pub returns: ConditionReturnType,
    pub availability_reason: Option<ConditionAvailabilityReasonMapping>,
}

/// Supported condition return domains.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ConditionReturnType {
    Bool,
    Enum(String),
}

/// A schema-owned localisable template for unavailable-choice explanations.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AvailabilityReasonDefinition {
    pub template: String,
    pub params: Vec<ParameterDefinition>,
    pub origin: Option<ProducerOrigin>,
}

/// Default availability reason mapping declared on a boolean condition.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ConditionAvailabilityReasonMapping {
    pub reason: AvailabilityReasonId,
    pub args: BTreeMap<String, AvailabilityReasonArgBinding>,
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
pub struct EffectDefinition {
    pub modes: BTreeSet<EffectMode>,
    pub params: Vec<ParameterDefinition>,
}
