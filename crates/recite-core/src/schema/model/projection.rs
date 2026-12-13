//! Presentation projectors and the host queries they call.

use std::collections::BTreeMap;

use super::{MetadataTarget, ParameterDefinition, SchemaLiteralValue, SchemaTypeRef};
use crate::AvailabilityReasonId;

/// A schema-global pure host query available to presentation projectors.
#[derive(Clone, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub struct ProjectionQueryFunctionDefinition {
    pub params: Vec<ParameterDefinition>,
    pub returns: SchemaTypeRef,
    pub max_calls_per_event: Option<u32>,
}

impl ProjectionQueryFunctionDefinition {
    #[must_use]
    pub fn new(returns: SchemaTypeRef) -> Self {
        Self {
            params: Vec::new(),
            returns,
            max_calls_per_event: None,
        }
    }
}

/// A schema-owned presentation projector declaration.
#[derive(Clone, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub struct SchemaPresentationProjectorDefinition {
    pub candidates: SchemaProjectionSelector,
    pub inputs: Vec<ProjectionInput>,
    pub queries: BTreeMap<String, ProjectionQueryDefinition>,
    pub outputs: BTreeMap<String, PresentationAffordanceOutputDefinition>,
}

impl SchemaPresentationProjectorDefinition {
    #[must_use]
    pub fn new(candidates: SchemaProjectionSelector) -> Self {
        Self {
            candidates,
            inputs: Vec::new(),
            queries: BTreeMap::new(),
            outputs: BTreeMap::new(),
        }
    }
}

/// Candidate set selected by a schema-owned projector.
#[derive(Clone, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub enum SchemaProjectionSelector {
    RuntimeEvent {
        kind: String,
    },
    MetadataKey {
        target: MetadataTarget,
        key: String,
    },
    MetadataSet {
        target: MetadataTarget,
        required_keys: Vec<String>,
    },
    AvailabilityReason {
        reason_id: AvailabilityReasonId,
    },
}

/// A typed projector input.
#[derive(Clone, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub struct ProjectionInput {
    pub name: String,
    pub source: SchemaProjectionInputSource,
    pub type_ref: SchemaTypeRef,
    pub required: bool,
}

impl ProjectionInput {
    /// An optional input, as a declaration without `required` is.
    #[must_use]
    pub fn new(
        name: impl Into<String>,
        source: SchemaProjectionInputSource,
        type_ref: SchemaTypeRef,
    ) -> Self {
        Self {
            name: name.into(),
            source,
            type_ref,
            required: false,
        }
    }
}

/// Schema-manifest input sources for presentation projection.
#[derive(Clone, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub enum SchemaProjectionInputSource {
    EventKind,
    CandidateLineId,
    CandidateChoiceId,
    CandidateEffectRequestId,
    CandidateBlockId,
    CandidateProject,
    CandidateMetadata {
        key: String,
        occurrence: MetadataOccurrence,
    },
    AvailabilityReasonArg {
        name: String,
    },
    Literal(SchemaLiteralValue),
}

/// How a projector reads repeated candidate metadata.
#[derive(Clone, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub enum MetadataOccurrence {
    Only,
    First,
    Last,
    Index(u32),
    All,
}

/// A named projector query call.
#[derive(Clone, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub struct ProjectionQueryDefinition {
    pub function: String,
    pub args: Vec<ProjectionInputRef>,
}

impl ProjectionQueryDefinition {
    #[must_use]
    pub fn new(function: impl Into<String>) -> Self {
        Self {
            function: function.into(),
            args: Vec::new(),
        }
    }
}

/// Reference to a projector input or query result.
#[derive(Clone, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub enum ProjectionInputRef {
    Input { name: String },
    QueryResult { name: String },
}

/// A schema-owned output affordance declaration.
#[derive(Clone, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub struct PresentationAffordanceOutputDefinition {
    pub target: ProjectionOutputTarget,
    pub kind: String,
    pub slot: String,
    pub label: Option<PresentationLabelDefinition>,
    pub fields: BTreeMap<String, PresentationAffordanceFieldDefinition>,
}

impl PresentationAffordanceOutputDefinition {
    #[must_use]
    pub fn new(
        target: ProjectionOutputTarget,
        kind: impl Into<String>,
        slot: impl Into<String>,
    ) -> Self {
        Self {
            target,
            kind: kind.into(),
            slot: slot.into(),
            label: None,
            fields: BTreeMap::new(),
        }
    }
}

/// Runtime presentation target for an output affordance.
#[derive(Clone, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub enum ProjectionOutputTarget {
    Candidate,
    Event,
    Prompt,
}

/// Schema-owned localisable template for presentation labels.
#[derive(Clone, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub struct PresentationLabelDefinition {
    pub template_id: String,
    pub source_text: String,
    pub args: BTreeMap<String, PresentationLabelArgDefinition>,
}

impl PresentationLabelDefinition {
    #[must_use]
    pub fn new(template_id: impl Into<String>, source_text: impl Into<String>) -> Self {
        Self {
            template_id: template_id.into(),
            source_text: source_text.into(),
            args: BTreeMap::new(),
        }
    }
}

/// A typed presentation label placeholder binding.
#[derive(Clone, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub struct PresentationLabelArgDefinition {
    pub source: ProjectionInputRef,
    pub type_ref: SchemaTypeRef,
}

impl PresentationLabelArgDefinition {
    #[must_use]
    pub fn new(source: ProjectionInputRef, type_ref: SchemaTypeRef) -> Self {
        Self { source, type_ref }
    }
}

/// A typed output field binding.
#[derive(Clone, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub struct PresentationAffordanceFieldDefinition {
    pub source: PresentationAffordanceFieldSource,
    pub type_ref: SchemaTypeRef,
}

impl PresentationAffordanceFieldDefinition {
    #[must_use]
    pub fn new(source: PresentationAffordanceFieldSource, type_ref: SchemaTypeRef) -> Self {
        Self { source, type_ref }
    }
}

/// Source for a typed output field.
#[derive(Clone, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub enum PresentationAffordanceFieldSource {
    Input { name: String },
    QueryResult { name: String },
    Literal(SchemaLiteralValue),
}
