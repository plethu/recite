//! Metadata keys and the value domains they draw from.

use std::collections::{BTreeMap, BTreeSet};

use super::{ContextualMetadataProvenance, FlatMetadataProvenance, SchemaTypeRef};

/// A declared metadata key.
#[derive(Clone, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub struct MetadataDefinition {
    pub targets: BTreeSet<MetadataTarget>,
    pub type_ref: SchemaTypeRef,
    pub repeatable: bool,
    pub domain: Option<String>,
}

impl MetadataDefinition {
    #[must_use]
    pub fn new(targets: BTreeSet<MetadataTarget>, type_ref: SchemaTypeRef) -> Self {
        Self {
            targets,
            type_ref,
            repeatable: false,
            domain: None,
        }
    }
}

/// A named metadata value domain.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum MetadataDomainDefinition {
    Flat(FlatMetadataDomain),
    Contextual(ContextualMetadataDomain),
}

/// A deterministic flat set of valid metadata symbol values.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
#[non_exhaustive]
pub struct FlatMetadataDomain {
    pub values: BTreeSet<String>,
    pub provenance: FlatMetadataProvenance,
}

/// A deterministic context-indexed set of valid metadata symbol values.
#[derive(Clone, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub struct ContextualMetadataDomain {
    pub selector: MetadataContextSelector,
    pub values_by_context: BTreeMap<String, BTreeSet<String>>,
    pub missing_context: MissingMetadataContextPolicy,
    pub provenance: ContextualMetadataProvenance,
}

impl ContextualMetadataDomain {
    /// A domain with no values whose unresolved context is a diagnostic, as a declaration without
    /// `missing_context` has.
    #[must_use]
    pub fn new(selector: MetadataContextSelector) -> Self {
        Self {
            selector,
            values_by_context: BTreeMap::new(),
            missing_context: MissingMetadataContextPolicy::Diagnostic,
            provenance: ContextualMetadataProvenance::default(),
        }
    }
}

/// The v1 metadata context selector slice.
#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub enum MetadataContextSelector {
    FieldSpeaker,
    MetadataKey(String),
}

/// Policy used when a contextual domain selector cannot resolve context.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum MissingMetadataContextPolicy {
    Diagnostic,
    Empty,
    Fallback { domain: String },
}

/// Authoring targets that metadata may attach to.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub enum MetadataTarget {
    Block,
    Choice,
    Line,
    Project,
}
