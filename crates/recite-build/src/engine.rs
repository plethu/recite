use recite_compiler::{
    authoring::{
        BuildCandidate, BuildCheck, BuildControl, BuildEngine, BuildFailure, BuildFailureReason,
        BuildRequest,
    },
    compile::{CompileOptions, CompileRequest},
};
use recite_core::{
    Diagnostic,
    compiled::{
        CompiledAssetHeader, CompiledDialogue, SchemaFingerprint,
        encode_compiled_dialogue_messagepack_under,
    },
};

use super::request::{ProjectBuildRequest, ProjectBuildTarget};

/// A compiler-backed engine that keeps every candidate in memory.
///
/// This adapter owns no filesystem publisher and never writes project output.
/// Preparation has already established the manifest, schema, source, and
/// discovery validation boundary; the engine only compiles those immutable
/// inputs into deterministic candidates for a later host publisher.
#[derive(Clone, Debug)]
#[non_exhaustive]
pub struct ProjectBuildEngine {
    request: BuildRequest,
    targets: Vec<ProjectBuildTarget>,
    diagnostics: Vec<Diagnostic>,
}

impl ProjectBuildEngine {
    /// Create an engine for a prepared project request.
    #[must_use]
    pub fn new(request: &ProjectBuildRequest) -> Self {
        Self {
            request: request.build_request().clone(),
            targets: request.targets().to_vec(),
            diagnostics: request.diagnostics().to_vec(),
        }
    }

    fn compile(
        &self,
        request: &BuildRequest,
        control: &BuildControl,
    ) -> Result<Option<CompiledDialogue>, BuildFailure> {
        if request != &self.request {
            return Err(BuildFailure::Engine {
                reason: BuildFailureReason::Host,
            });
        }
        compile_first(request, &self.targets, control)
    }
}

/// The dialogue `request` builds, with its first target's header and its canonical identity
/// prepared, or none when it has no targets or the build is cancelled first. What an engine's
/// first candidate decodes to, without encoding it.
pub(crate) fn dialogue(
    request: &ProjectBuildRequest,
    control: &BuildControl,
) -> Result<Option<CompiledDialogue>, BuildFailure> {
    compile_first(request.build_request(), request.targets(), control)?
        .map(|dialogue| {
            CompiledDialogue::prepare(dialogue.into_payload()).map_err(|_| BuildFailure::Engine {
                reason: BuildFailureReason::InvalidOutput,
            })
        })
        .transpose()
}

fn compile_first(
    request: &BuildRequest,
    targets: &[ProjectBuildTarget],
    control: &BuildControl,
) -> Result<Option<CompiledDialogue>, BuildFailure> {
    let Some(first) = targets.first() else {
        return Ok(None);
    };
    if control.cancellation().is_some() {
        return Ok(None);
    }
    let report = CompileRequest::from_build_request(
        request,
        compile_options(first.asset_id(), request.fingerprints().schema())?,
    )
    .model()
    .map_err(|_| BuildFailure::Engine {
        reason: BuildFailureReason::InvalidOutput,
    })?;
    match report.dialogue {
        Some(dialogue) => Ok(Some(dialogue)),
        None if !report.diagnostics.is_empty() => Err(BuildFailure::Diagnostics {
            diagnostics: report.diagnostics,
        }),
        None => Err(BuildFailure::Engine {
            reason: BuildFailureReason::InvalidOutput,
        }),
    }
}

impl BuildEngine for ProjectBuildEngine {
    fn check(&mut self, _request: &BuildRequest, _control: &BuildControl) -> BuildCheck {
        BuildCheck::new(
            &self.request,
            self.diagnostics.clone(),
            recite_compiler::authoring::FreshnessAssessment::not_assessed(
                self.request.fingerprints().clone(),
            ),
        )
    }

    fn build(
        &mut self,
        request: &BuildRequest,
        control: &BuildControl,
    ) -> Result<Vec<BuildCandidate>, BuildFailure> {
        let Some(dialogue) = self.compile(request, control)? else {
            return Ok(Vec::new());
        };
        let headers = self
            .targets
            .iter()
            .map(|target| asset_header(target.asset_id(), request.fingerprints().schema()))
            .collect::<Result<Vec<_>, _>>()?;
        let encoded =
            encode_compiled_dialogue_messagepack_under(&dialogue, &headers).map_err(|_| {
                BuildFailure::Engine {
                    reason: BuildFailureReason::InvalidOutput,
                }
            })?;
        let mut candidates = Vec::with_capacity(self.targets.len());
        for (index, (target, messagepack)) in self.targets.iter().zip(encoded).enumerate() {
            // A build cancelled during compilation still returns its first candidate.
            if index != 0 && control.cancellation().is_some() {
                break;
            }
            candidates.push(BuildCandidate::new(target.target().clone(), messagepack));
            if control.cancellation().is_some() {
                break;
            }
        }
        Ok(candidates)
    }
}

/// The header a build writes `asset_id` with. Every target of a build shares its tables and
/// differs only here.
pub(crate) fn asset_header(
    asset_id: &str,
    schema_fingerprint: &SchemaFingerprint,
) -> Result<CompiledAssetHeader, BuildFailure> {
    let options = compile_options(asset_id, schema_fingerprint)?;
    Ok(CompiledAssetHeader::messagepack_v0(
        options.compiler_version,
        options.asset_id,
        options.source_map_id,
        options.schema_fingerprint,
    ))
}

fn compile_options(
    asset_id: &str,
    schema_fingerprint: &SchemaFingerprint,
) -> Result<CompileOptions, BuildFailure> {
    CompileOptions::for_asset(asset_id, schema_fingerprint.clone()).map_err(|_| {
        BuildFailure::Engine {
            reason: BuildFailureReason::InvalidOutput,
        }
    })
}
