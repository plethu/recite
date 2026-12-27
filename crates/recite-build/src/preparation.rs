use std::collections::BTreeMap;
use std::path::Path;

use recite_compiler::authoring::{AuthoringError, BuildGeneration, SnapshotGeneration};
use recite_config::{
    DeclaredSchema, DiscoveryDiagnostic, ProjectDiscoveryError, ProjectDiscoveryReport,
    discover_project,
};
use recite_core::{Diagnostic, has_errors};

use super::request::{
    ProjectBuildPreparation, ProjectBuildPreparationError, ProjectBuildRequest, ProjectBuildTarget,
};
use super::sources::check_sources;

mod inputs;
#[cfg(test)]
mod tests;

pub(super) fn prepare(
    project_root: &Path,
    generation: BuildGeneration,
    snapshot_generation: SnapshotGeneration,
    previous: Option<&ProjectBuildRequest>,
) -> Result<ProjectBuildPreparation, ProjectBuildPreparationError> {
    let discovery = match discover_project(project_root) {
        Ok(report) => report,
        Err(error) => return classify_discovery_error(error),
    };
    prepare_discovered_with_previous(
        &discovery,
        generation,
        snapshot_generation,
        previous,
        SourceCheck::BeforeBuild,
    )
}

pub fn prepare_discovered(
    discovery: &ProjectDiscoveryReport,
    generation: BuildGeneration,
    snapshot_generation: SnapshotGeneration,
) -> Result<ProjectBuildPreparation, ProjectBuildPreparationError> {
    prepare_discovered_with_previous(
        discovery,
        generation,
        snapshot_generation,
        None,
        SourceCheck::BeforeBuild,
    )
}

/// When preparation lowers and validates a project's sources.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum SourceCheck {
    /// Before the request is ready, so malformed sources are rejected here.
    BeforeBuild,
    /// Not at all: the compile lowers and validates them anyway, so a caller that treats a
    /// rejected preparation and a failed compile alike prepares again with
    /// [`BeforeBuild`](Self::BeforeBuild) only when the compile fails.
    ByBuild,
}

pub(crate) fn prepare_discovered_with_previous(
    discovery: &ProjectDiscoveryReport,
    generation: BuildGeneration,
    snapshot_generation: SnapshotGeneration,
    previous: Option<&ProjectBuildRequest>,
    source_check: SourceCheck,
) -> Result<ProjectBuildPreparation, ProjectBuildPreparationError> {
    let discovered = discovery.manifest();
    let project_root = discovered.project_root().to_owned();
    let manifest = discovered.source().clone();
    let check = match discovery.check() {
        Ok(check) => check,
        // Files that can't be read are reported even when the schema can't be read either.
        Err(_) if discovery.files().is_err() => {
            let mut diagnostics: Vec<_> = discovery
                .diagnostics()
                .iter()
                .map(DiscoveryDiagnostic::as_core_diagnostic)
                .collect();
            diagnostics.extend(source_diagnostics(discovery, &DeclaredSchema::Invalid)?);
            sort_diagnostics(&mut diagnostics);
            return Ok(ProjectBuildPreparation::Rejected { diagnostics });
        }
        Err(error) => return Err(schema_failure(error)),
    };
    let schema_key = check.schema_key().cloned();
    let (declared, mut diagnostics) = check.into_parts();
    let documents = match (discovery.files(), &declared) {
        (Ok(files), DeclaredSchema::Absent | DeclaredSchema::Loaded(_)) => files.documents(),
        _ => {
            diagnostics.extend(source_diagnostics(discovery, &declared)?);
            sort_diagnostics(&mut diagnostics);
            return Ok(ProjectBuildPreparation::Rejected { diagnostics });
        }
    };
    let schema = declared.loaded().cloned();
    let unchanged = previous.filter(|request| {
        inputs::unchanged(
            request,
            discovery,
            documents,
            schema.as_ref(),
            schema_key.as_ref(),
        )
    });
    let mut captured = unchanged.map(|previous| previous.build_request().clone());
    if unchanged.is_none() && diagnostics.is_empty() && !documents.is_empty() {
        let build = inputs::capture(
            discovery,
            documents,
            schema.as_ref(),
            schema_key.clone(),
            generation,
            snapshot_generation,
        )?;
        let validation = match source_check {
            SourceCheck::BeforeBuild => recite_compiler::compile::validate_build_request(&build),
            SourceCheck::ByBuild => Vec::new(),
        };
        captured = Some(build);
        if !validation.is_empty() {
            // Preserve the authoring diagnostic boundary for malformed sources.
            diagnostics.extend(source_diagnostics(discovery, &declared)?);
        }
    } else if unchanged.is_none() {
        diagnostics.extend(source_diagnostics(discovery, &declared)?);
    }
    sort_diagnostics(&mut diagnostics);
    if has_errors(&diagnostics) {
        return Ok(ProjectBuildPreparation::Rejected { diagnostics });
    }

    if documents.is_empty() {
        return Err(ProjectBuildPreparationError::NoInputs);
    }

    let build = if let Some(captured) = captured {
        captured
    } else {
        inputs::capture(
            discovery,
            documents,
            schema.as_ref(),
            schema_key,
            generation,
            snapshot_generation,
        )?
    };
    let mut targets = BTreeMap::new();
    for scene in &manifest.manifest().scenes {
        let target = ProjectBuildTarget::new(&scene.asset)?;
        targets.entry(scene.asset.clone()).or_insert(target);
    }

    Ok(ProjectBuildPreparation::Ready(Box::new(
        ProjectBuildRequest {
            project_root,
            manifest,
            schema,
            build,
            targets: targets.into_values().collect(),
            diagnostics,
        },
    )))
}

fn source_diagnostics(
    discovery: &ProjectDiscoveryReport,
    schema: &DeclaredSchema,
) -> Result<Vec<Diagnostic>, ProjectBuildPreparationError> {
    match check_sources(discovery, schema) {
        Ok(kernel) => Ok(kernel.snapshot().diagnostics().iter().cloned().collect()),
        Err(AuthoringError::InvalidSchema { diagnostics }) => Ok(diagnostics),
        Err(error) => Err(ProjectBuildPreparationError::Authoring {
            message: error.to_string(),
        }),
    }
}

pub fn classify_discovery_error(
    error: ProjectDiscoveryError,
) -> Result<ProjectBuildPreparation, ProjectBuildPreparationError> {
    match error {
        ProjectDiscoveryError::NotFound { .. }
        | ProjectDiscoveryError::Read { .. }
        | ProjectDiscoveryError::NonUtf8 { .. } => {
            Err(ProjectBuildPreparationError::Discovery(error))
        }
        ProjectDiscoveryError::Malformed { .. }
        | ProjectDiscoveryError::MissingFormatVersion { .. }
        | ProjectDiscoveryError::UnsupportedFormatVersion { .. }
        | ProjectDiscoveryError::InvalidSourceRoot { .. }
        | ProjectDiscoveryError::InvalidExclude { .. }
        | ProjectDiscoveryError::DuplicateRoot { .. } => Ok(ProjectBuildPreparation::Rejected {
            diagnostics: error.diagnostics(),
        }),
        _ => Err(ProjectBuildPreparationError::Discovery(error)),
    }
}

fn schema_failure(error: recite_config::ProjectSchemaError) -> ProjectBuildPreparationError {
    match error {
        recite_config::ProjectSchemaError::InvalidPath { path, reason } => {
            ProjectBuildPreparationError::InvalidSchemaPath { path, reason }
        }
        recite_config::ProjectSchemaError::OutsideProject { declared, resolved } => {
            ProjectBuildPreparationError::SchemaOutsideProject { declared, resolved }
        }
        recite_config::ProjectSchemaError::Read { path, source } => {
            ProjectBuildPreparationError::Read {
                path,
                message: source.to_string(),
            }
        }
        _ => ProjectBuildPreparationError::Schema {
            message: error.to_string(),
        },
    }
}

fn sort_diagnostics(diagnostics: &mut [Diagnostic]) {
    diagnostics.sort_by(|left, right| {
        left.span
            .file
            .cmp(&right.span.file)
            .then(left.span.start.cmp(&right.span.start))
            .then(left.code.as_str().cmp(right.code.as_str()))
            .then(left.message.cmp(&right.message))
    });
}
