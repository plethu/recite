//! Per-asset work is shared only within one filesystem freshness assessment.
use super::super::{ProjectManifestSource, ProjectScene};
use crate::{
    Diagnostic,
    compiled::{
        CompiledDialogue, DialogueRef, SchemaFingerprint, canonical_source_fingerprint,
        views::{DialogueReadError, SchemaFingerprintView, SourceFileView},
    },
};
use std::collections::{BTreeMap, BTreeSet};

pub(super) enum SourceIssue {
    Stale,
    Missing,
}

/// Borrowed asset freshness checks reusable for scenes sharing that asset.
/// Current source text is fingerprinted once and is not retained.
pub struct ProjectAssetFreshness<'a> {
    pub(super) asset: DialogueRef<'a>,
    pub(super) speakers: BTreeSet<&'a str>,
    pub(super) source_issues: Vec<(&'a str, SourceIssue)>,
    /// Project sources the asset was not built from, by project-relative path.
    pub(super) added_sources: Vec<String>,
    pub(super) schema_stale: bool,
}

impl<'a> ProjectAssetFreshness<'a> {
    #[must_use]
    pub fn new(
        asset: &'a CompiledDialogue,
        current_sources: &BTreeMap<&str, Option<&str>>,
        current_schema: Option<SchemaFingerprint>,
    ) -> Self {
        let Ok(assessment) = Self::assess(
            asset.into(),
            asset.sources.iter().map(|source| Ok::<_, !>(source.into())),
            asset.speakers.iter().map(|speaker| Ok(speaker.id.as_str())),
            current_sources,
            current_schema.is_some_and(|current| asset.header.schema_fingerprint != current),
        );
        assessment
    }

    /// Check a borrowed asset without materializing dialogue rows.
    pub fn read(
        asset: DialogueRef<'a>,
        current_sources: &BTreeMap<&str, Option<&str>>,
        current_schema: Option<&SchemaFingerprint>,
    ) -> Result<Self, DialogueReadError> {
        Self::assess(
            asset,
            asset.sources().iter(),
            asset.speakers().iter(),
            current_sources,
            current_schema.is_some_and(|current| {
                asset.header().schema_fingerprint() != SchemaFingerprintView::from(current)
            }),
        )
    }

    fn assess<E>(
        asset: DialogueRef<'a>,
        sources: impl Iterator<Item = Result<SourceFileView<'a>, E>>,
        speakers: impl Iterator<Item = Result<&'a str, E>>,
        current_sources: &BTreeMap<&str, Option<&str>>,
        schema_stale: bool,
    ) -> Result<Self, E> {
        let mut source_issues = Vec::new();
        for source in sources {
            let source = source?;
            let issue = match current_sources.get(source.path) {
                Some(Some(current)) => {
                    let fingerprint = canonical_source_fingerprint(current);
                    if fingerprint.algorithm().as_str() == source.algorithm
                        && fingerprint.digest().as_bytes() == source.digest
                    {
                        continue;
                    }
                    SourceIssue::Stale
                }
                Some(None) | None => SourceIssue::Missing,
            };
            source_issues.push((source.path, issue));
        }
        Ok(Self {
            asset,
            speakers: speakers.collect::<Result<_, E>>()?,
            source_issues,
            added_sources: Vec::new(),
            schema_stale,
        })
    }

    /// Record project sources that exist now but were not part of the build; they make the asset
    /// stale just as a changed source does.
    #[must_use]
    pub fn with_added_sources(mut self, added: impl IntoIterator<Item = String>) -> Self {
        self.added_sources = added.into_iter().collect();
        self.added_sources.sort();
        self
    }

    /// Render scene-specific diagnostics in their existing order and source spans.
    #[must_use]
    pub fn validate_scene_source(
        &self,
        source: &ProjectManifestSource,
        scene_index: usize,
        scene: &ProjectScene,
    ) -> Vec<Diagnostic> {
        super::validate_scene(
            source.file(),
            source.source_text_ref(),
            Some(source.spans_ref()),
            scene_index,
            scene,
            self,
        )
    }
}
