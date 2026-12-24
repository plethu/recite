use std::collections::{BTreeMap, BTreeSet};

use crate::ast::InterpolationType;
use crate::compiled::SchemaFingerprint;
use crate::{AvailabilityReasonId, compiled::ContentFingerprint};

mod call_arguments;
mod canonical;
mod freshness;
mod functions;
mod metadata;
mod producer;
mod producer_validation;
mod projection;
mod spelling;

pub use call_arguments::{
    ArgumentPlaces, MisplacedArgument, first_ambiguous_argument, first_shared_type,
};
pub use freshness::{
    ContentFingerprintFreshness, SchemaProducerFreshness, compare_schema_producer_freshness,
    compare_schema_producer_freshness_detailed,
};
pub use functions::{
    AvailabilityReasonArgBinding, AvailabilityReasonDefinition, ConditionAvailabilityReasonMapping,
    ConditionDefinition, ConditionReturnType, EffectDefinition, SchemaLiteralValue,
};
pub use metadata::{
    ContextualMetadataDomain, FlatMetadataDomain, MetadataContextSelector, MetadataDefinition,
    MetadataDomainDefinition, MetadataTarget, MissingMetadataContextPolicy,
};
pub use producer::{
    ContextualMetadataProvenance, FlatMetadataProvenance, ProducerFingerprint,
    ProducerFingerprintMismatch, ProducerFreshness, ProducerIdentity, ProducerIdentityError,
    ProducerIdentityPart, ProducerMetadata, ProducerMetadataValue, ProducerOrigin,
    compare_producer_fingerprints, producer_content_fingerprint,
};
pub(crate) use producer::{ProducerContentFingerprintError, producer_content_fingerprint_detailed};
pub(crate) use producer_validation::{is_json_number_lexeme, is_namespaced_extension_key};
pub use projection::{
    MetadataOccurrence, PresentationAffordanceFieldDefinition, PresentationAffordanceFieldSource,
    PresentationAffordanceOutputDefinition, PresentationLabelArgDefinition,
    PresentationLabelDefinition, ProjectionInput, ProjectionInputRef, ProjectionOutputTarget,
    ProjectionQueryDefinition, ProjectionQueryFunctionDefinition,
    SchemaPresentationProjectorDefinition, SchemaProjectionInputSource, SchemaProjectionSelector,
};
#[must_use]
pub fn canonical_schema_fingerprint(schema: &ProjectSchema) -> SchemaFingerprint {
    SchemaFingerprint::Fingerprint(schema.canonical_content_fingerprint())
}

/// Canonical, deterministic schema model consumed by compiler and tooling.
#[derive(Clone, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub struct ProjectSchema {
    pub schema_version: u32,
    pub types: BTreeMap<String, SchemaTypeDefinition>,
    pub registries: BTreeMap<String, RegistryDefinition>,
    pub speakers: BTreeMap<String, SpeakerDefinition>,
    pub inputs: BTreeMap<String, InputDefinition>,
    pub conditions: BTreeMap<String, ConditionDefinition>,
    pub availability_reasons: BTreeMap<AvailabilityReasonId, AvailabilityReasonDefinition>,
    pub effects: BTreeMap<String, EffectDefinition>,
    pub metadata_domains: BTreeMap<String, MetadataDomainDefinition>,
    pub metadata: BTreeMap<String, MetadataDefinition>,
    pub projection_queries: BTreeMap<String, ProjectionQueryFunctionDefinition>,
    pub presentation_projectors: BTreeMap<String, SchemaPresentationProjectorDefinition>,
    pub markup: BTreeMap<String, MarkupDefinition>,
    pub producer_metadata: Option<ProducerMetadata>,
}

impl ProjectSchema {
    #[must_use]
    pub fn empty_v1() -> Self {
        Self {
            schema_version: 1,
            types: BTreeMap::new(),
            registries: BTreeMap::new(),
            speakers: BTreeMap::new(),
            inputs: BTreeMap::new(),
            conditions: BTreeMap::new(),
            availability_reasons: BTreeMap::new(),
            effects: BTreeMap::new(),
            metadata_domains: BTreeMap::new(),
            metadata: BTreeMap::new(),
            projection_queries: BTreeMap::new(),
            presentation_projectors: BTreeMap::new(),
            markup: BTreeMap::new(),
            producer_metadata: None,
        }
    }

    #[must_use]
    pub fn canonical_fingerprint(&self) -> SchemaFingerprint {
        canonical_schema_fingerprint(self)
    }

    #[must_use]
    pub fn canonical_content_fingerprint(&self) -> ContentFingerprint {
        canonical::compute_canonical_fingerprint(self)
    }
}

/// Schema-level type definitions.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum SchemaTypeDefinition {
    Enum(EnumTypeDefinition),
}

/// A closed set of stable string variants.
#[derive(Clone, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub struct EnumTypeDefinition {
    pub values: BTreeSet<String>,
    /// What generated code calls it, instead of a name made from the schema's.
    pub code_name: Option<String>,
    /// What generated code calls some of the values, by value.
    pub value_code_names: BTreeMap<String, String>,
}

impl EnumTypeDefinition {
    #[must_use]
    pub fn new(values: BTreeSet<String>) -> Self {
        Self {
            values,
            code_name: None,
            value_code_names: BTreeMap::new(),
        }
    }
}

/// A type reference used by parameters, metadata, and constraints.
#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub enum SchemaTypeRef {
    String,
    Symbol,
    Int,
    Float,
    Bool,
    Speaker,
    Enum(String),
    Registry(String),
    Array(Box<SchemaTypeRef>),
}

/// A generated snapshot of stable project content IDs.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
#[non_exhaustive]
pub struct RegistryDefinition {
    pub values: BTreeSet<String>,
    pub origin: Option<ProducerOrigin>,
    pub value_origins: BTreeMap<String, ProducerOrigin>,
    pub producer_fingerprints: Vec<ProducerFingerprint>,
}

impl RegistryDefinition {
    #[must_use]
    pub fn new(values: BTreeSet<String>) -> Self {
        Self {
            values,
            ..Self::default()
        }
    }
}

/// A value the game supplies for scene text to read, named by placeholders.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub struct InputDefinition {
    pub value_type: InterpolationType,
}

impl InputDefinition {
    #[must_use]
    pub fn new(value_type: InterpolationType) -> Self {
        Self { value_type }
    }
}

/// A declared speaker ID.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
#[non_exhaustive]
pub struct SpeakerDefinition {
    pub display_name: Option<String>,
    /// What generated code calls it, instead of a name made from the schema's.
    pub code_name: Option<String>,
}

impl SpeakerDefinition {
    /// A speaker shown to players as `display_name` rather than by its ID.
    #[must_use]
    pub fn named(display_name: impl Into<String>) -> Self {
        Self {
            display_name: Some(display_name.into()),
            code_name: None,
        }
    }
}

/// A named typed parameter.
#[derive(Clone, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub struct ParameterDefinition {
    pub name: String,
    pub type_ref: SchemaTypeRef,
    /// What generated code calls it, instead of a name made from the schema's.
    pub code_name: Option<String>,
}

impl ParameterDefinition {
    #[must_use]
    pub fn new(name: impl Into<String>, type_ref: SchemaTypeRef) -> Self {
        Self {
            name: name.into(),
            type_ref,
            code_name: None,
        }
    }
}

/// A declared inline markup tag.
#[derive(Clone, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub struct MarkupDefinition {
    pub requires_closing: bool,
    pub translatable: bool,
    pub allows_nesting: bool,
}

impl MarkupDefinition {
    /// A tag that allows nesting, as a declaration without `allows_nesting` does.
    #[must_use]
    pub fn new(requires_closing: bool, translatable: bool) -> Self {
        Self {
            requires_closing,
            translatable,
            allows_nesting: true,
        }
    }
}
