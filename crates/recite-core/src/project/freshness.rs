mod assessment;
use crate::diagnostic_contracts::arguments;
use crate::diagnostic_contracts::freshness as freshness_contracts;
use crate::diagnostic_contracts::project as project_contracts;
pub use assessment::ProjectAssetFreshness;
use assessment::SourceIssue;

use super::{ProjectFreshnessInput, ProjectManifestSource, spans::scene_key_span};
use crate::{
    Diagnostic, compiled::COMPILED_ASSET_FORMAT_VERSION_V0,
    compiled::COMPILER_COMPATIBILITY_VERSION_V0, toml_spans::TomlSpanIndex,
};

/// Validate one decoded asset against the project scene and current source/schema state.
#[must_use]
pub fn validate_project_freshness(
    file: &str,
    source: &str,
    input: ProjectFreshnessInput<'_>,
) -> Vec<Diagnostic> {
    let spans = toml_edit::Document::parse(source.to_owned())
        .ok()
        .map(|document| TomlSpanIndex::from_document(&document));
    validate_project_freshness_with_spans(file, source, input, spans.as_ref())
}

/// Validate freshness from a parsed project source without reparsing its TOML.
#[must_use]
pub fn validate_project_freshness_source(
    source: &ProjectManifestSource,
    input: ProjectFreshnessInput<'_>,
) -> Vec<Diagnostic> {
    validate_project_freshness_with_spans(
        source.file(),
        source.source_text_ref(),
        input,
        Some(source.spans_ref()),
    )
}

fn validate_project_freshness_with_spans(
    file: &str,
    source: &str,
    input: ProjectFreshnessInput<'_>,
    spans: Option<&TomlSpanIndex>,
) -> Vec<Diagnostic> {
    let assessment = ProjectAssetFreshness::new(
        input.asset,
        &input.current_sources,
        input.current_schema_fingerprint,
    );
    validate_scene(
        file,
        source,
        spans,
        input.scene_index,
        input.scene,
        &assessment,
    )
}

fn validate_scene(
    file: &str,
    source: &str,
    spans: Option<&TomlSpanIndex>,
    scene_index: usize,
    scene: &super::ProjectScene,
    assessment: &ProjectAssetFreshness<'_>,
) -> Vec<Diagnostic> {
    let mut diagnostics = Vec::new();

    if assessment
        .asset
        .block_lookup
        .as_slice()
        .binary_search_by(|entry| entry.id.as_str().cmp(scene.block.as_str()))
        .is_err()
    {
        diagnostics.push(project_contracts::UNKNOWN_START_BLOCK.error(
            format!(
                "scene '{}' references unknown block '{}'",
                scene.id, scene.block
            ),
            scene_key_span(file, source, spans, scene_index, "block"),
            arguments::SceneIdBlock {
                scene_id: scene.id.clone(),
                block: scene.block.clone(),
            },
        ));
    }

    for participant in &scene.participants {
        if !assessment.speakers.is_empty() && !assessment.speakers.contains(participant.as_str()) {
            diagnostics.push(project_contracts::COMPILED_ASSET_PARTICIPANT.error(
                format!(
                    "scene '{}' participant '{participant}' is not present in compiled asset '{}'",
                    scene.id, scene.asset
                ),
                scene_key_span(file, source, spans, scene_index, "participants"),
                arguments::SceneIdParticipantAsset {
                    scene_id: scene.id.clone(),
                    participant: participant.clone(),
                    asset: scene.asset.clone(),
                },
            ));
        }
    }

    let changed = assessment
        .source_issues
        .iter()
        .filter(|(_, issue)| matches!(issue, SourceIssue::Stale))
        .map(|(source, _)| source.path.clone())
        .collect::<Vec<_>>();
    for (contract, sources, message) in [
        (
            &freshness_contracts::STALE_SOURCE,
            &changed,
            "changed since it was built",
        ),
        (
            &freshness_contracts::ADDED_SOURCE,
            &assessment.added_sources,
            "added since it was built and not in it",
        ),
    ] {
        if sources.is_empty() {
            continue;
        }
        diagnostics.push(
            contract
                .error(
                    format!(
                        "compiled asset '{}' is out of date: {} {message}",
                        scene.asset,
                        sources.join(", ")
                    ),
                    scene_key_span(file, source, spans, scene_index, "asset"),
                    arguments::AssetSourcesCount {
                        asset: scene.asset.clone(),
                        sources: sources.join(", "),
                        count: sources.len(),
                    },
                )
                .with_registered_remediation_help(),
        );
    }

    for (compiled_source, issue) in &assessment.source_issues {
        if let SourceIssue::Missing = issue {
            diagnostics.push(project_contracts::MISSING_SOURCE_ASSET.error(
                format!(
                    "compiled asset '{}' references missing source '{}'",
                    scene.asset, compiled_source.path
                ),
                scene_key_span(file, source, spans, scene_index, "asset"),
                arguments::AssetSource {
                    asset: scene.asset.clone(),
                    source: compiled_source.path.clone(),
                },
            ));
        }
    }

    if assessment.schema_stale {
        diagnostics.push(
            freshness_contracts::STALE_SCHEMA
                .error(
                    format!(
                        "compiled asset '{}' has a stale schema fingerprint",
                        scene.asset
                    ),
                    scene_key_span(file, source, spans, scene_index, "asset"),
                    arguments::Asset {
                        asset: scene.asset.clone(),
                    },
                )
                .with_registered_remediation_help(),
        );
    }

    if assessment.asset.header.compiler_compatibility_version != COMPILER_COMPATIBILITY_VERSION_V0 {
        diagnostics.push(
            freshness_contracts::STALE_COMPILER
                .error(
                    format!(
                        "compiled asset '{}' uses compiler compatibility version {}, expected {}",
                        scene.asset,
                        assessment.asset.header.compiler_compatibility_version,
                        COMPILER_COMPATIBILITY_VERSION_V0
                    ),
                    scene_key_span(file, source, spans, scene_index, "asset"),
                    arguments::AssetVersionExpected {
                        asset: scene.asset.clone(),
                        version: assessment.asset.header.compiler_compatibility_version,
                        expected: COMPILER_COMPATIBILITY_VERSION_V0,
                    },
                )
                .with_registered_remediation_help(),
        );
    }

    if assessment.asset.header.format_version != COMPILED_ASSET_FORMAT_VERSION_V0 {
        diagnostics.push(project_contracts::UNSUPPORTED_ASSET_VERSION.error(
            format!(
                "compiled asset '{}' uses unsupported format version {}",
                scene.asset, assessment.asset.header.format_version
            ),
            scene_key_span(file, source, spans, scene_index, "asset"),
            arguments::AssetVersion {
                asset: scene.asset.clone(),
                version: assessment.asset.header.format_version,
            },
        ));
    }

    diagnostics
}
