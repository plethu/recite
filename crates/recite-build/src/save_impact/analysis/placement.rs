//! Where fallback save points are reported: grouped by block and reason on
//! the candidate block header, or on the manifest's scene when the block was
//! removed.

use std::collections::BTreeMap;
use std::path::Path;

use recite_config::PROJECT_MANIFEST_FILE;
use recite_core::diagnostic_contracts::arguments::{BlockCount, BlockCountLandmark};
use recite_core::diagnostic_contracts::save as contracts;
use recite_core::project::{ProjectManifest, project_scene_key_span};
use recite_core::{Diagnostic, DiagnosticSeverity, SourcePosition, SourceSpan};
use recite_runtime::resume::{
    ResumeFallbackReason, ResumeLandmark, SavePointImpact, SavePointOutcome,
};

use super::super::{BlockImpact, ManifestImpact, ProjectImpact};

/// Fallback save points counted by where they are reported and why.
#[derive(Default)]
pub(super) struct Groups(Vec<Group>);

struct Group {
    place: Place,
    block: String,
    reason: ResumeFallbackReason,
    count: usize,
}

/// Where a group is reported.
#[derive(PartialEq)]
enum Place {
    /// The candidate block's header.
    Source(SourceSpan),
    /// The `asset` key of the scenes writing each of these assets, since the block was removed.
    Scenes(Vec<String>),
}

impl Groups {
    /// Counts `point` once where its block still exists, otherwise once for each of `assets`.
    pub(super) fn add(&mut self, assets: &[String], point: &SavePointImpact) {
        let SavePointOutcome::Fallback { reason, .. } = &point.outcome else {
            return;
        };
        let place = match &point.candidate_block_span {
            Some(span) => Place::Source(span.clone()),
            None => Place::Scenes(assets.to_vec()),
        };
        self.count(place, point, reason);
    }

    fn count(&mut self, place: Place, point: &SavePointImpact, reason: &ResumeFallbackReason) {
        let block = point.block_id.as_str();
        // Points arrive block by block, so their group is nearly always the latest.
        if let Some(group) =
            self.0.iter_mut().rev().find(|group| {
                group.place == place && group.block == block && &group.reason == reason
            })
        {
            group.count += 1;
            return;
        }
        self.0.push(Group {
            place,
            block: block.to_owned(),
            reason: reason.clone(),
            count: 1,
        });
    }

    pub(super) fn place(
        self,
        root: &Path,
        manifest_path: &Path,
        manifest_text: &str,
        manifest: &ProjectManifest,
        impact: &mut ProjectImpact,
    ) {
        let mut on_manifest = Vec::new();
        let mut scenes = BTreeMap::new();
        for (index, scene) in manifest.scenes.iter().enumerate() {
            scenes.entry(scene.asset.as_str()).or_insert(index);
        }
        for group in self.0 {
            match &group.place {
                Place::Source(span) => {
                    let path = root.join(&span.file);
                    let path = std::fs::canonicalize(&path).unwrap_or(path);
                    impact.sources.entry(path).or_default().push(BlockImpact {
                        block: group.block.clone(),
                        diagnostic: group.diagnostic(span.clone()),
                    });
                }
                Place::Scenes(assets) => {
                    for asset in assets {
                        let span = scenes.get(asset.as_str()).map_or_else(
                            || SourceSpan::point(PROJECT_MANIFEST_FILE, SourcePosition::START),
                            |&scene| {
                                project_scene_key_span(
                                    PROJECT_MANIFEST_FILE,
                                    manifest_text,
                                    scene,
                                    "asset",
                                )
                            },
                        );
                        on_manifest.push(group.diagnostic(span));
                    }
                }
            }
        }
        if !on_manifest.is_empty() {
            impact.manifest = Some(ManifestImpact {
                path: manifest_path.to_owned(),
                text: manifest_text.into(),
                diagnostics: on_manifest,
            });
        }
    }
}

impl Group {
    fn diagnostic(&self, span: SourceSpan) -> Diagnostic {
        let (block, count) = (self.block.clone(), self.count);
        let message = format!("{count} save point(s) in block `{block}` fall back");
        let counted = BlockCount { block, count };
        let located = |landmark: &ResumeLandmark| BlockCountLandmark {
            block: counted.block.clone(),
            count,
            landmark: landmark_name(landmark),
        };
        let info = DiagnosticSeverity::Information;
        match &self.reason {
            ResumeFallbackReason::BlockRemoved => {
                contracts::FALLBACK_BLOCK_REMOVED.diagnostic(info, message, span, counted)
            }
            ResumeFallbackReason::LandmarkRemoved { landmark } => {
                contracts::FALLBACK_LANDMARK_REMOVED.diagnostic(
                    info,
                    message,
                    span,
                    located(landmark),
                )
            }
            ResumeFallbackReason::LandmarkMoved { landmark } => contracts::FALLBACK_LANDMARK_MOVED
                .diagnostic(info, message, span, located(landmark)),
            ResumeFallbackReason::LandmarkAmbiguous { landmark } => {
                contracts::FALLBACK_LANDMARK_AMBIGUOUS.diagnostic(
                    info,
                    message,
                    span,
                    located(landmark),
                )
            }
            ResumeFallbackReason::StatementsChanged {
                landmark: Some(landmark),
            } => contracts::FALLBACK_STATEMENTS_CHANGED.diagnostic(
                info,
                message,
                span,
                located(landmark),
            ),
            ResumeFallbackReason::StatementsChanged { landmark: None } => {
                contracts::FALLBACK_STATEMENTS_CHANGED_START
                    .diagnostic(info, message, span, counted)
            }
            ResumeFallbackReason::BranchRemoved => {
                contracts::FALLBACK_BRANCH_REMOVED.diagnostic(info, message, span, counted)
            }
            _ => contracts::FALLBACK.diagnostic(info, message, span, counted),
        }
    }
}

/// A line by its ID; a prompt by its line, or its first choice when it has none.
fn landmark_name(landmark: &ResumeLandmark) -> String {
    let id = match landmark {
        ResumeLandmark::Line(line) => Some(line.as_str()),
        ResumeLandmark::Prompt { line, choices } => line
            .as_ref()
            .map(|line| line.as_str())
            .or_else(|| choices.first().map(|choice| choice.as_str())),
        _ => None,
    };
    id.map_or_else(String::new, |id| format!("@{id}"))
}
