use std::collections::BTreeMap;
use std::path::Path;

use recite_compiler::authoring::{
    AuthoringKernel, AuthoringRequest, BuildGeneration, SnapshotGeneration,
};
use recite_config::{ProjectDiscoveryError, ProjectDiscoveryReport, discover_project};
use recite_core::{Diagnostic, has_errors, schema::ProjectSchema};

use super::request::{
    ProjectBuildPreparation, ProjectBuildPreparationError, ProjectBuildRequest, ProjectBuildTarget,
};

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
    check: SourceCheck,
) -> Result<ProjectBuildPreparation, ProjectBuildPreparationError> {
    let discovered = discovery.manifest();
    let project_root = discovered.project_root().to_owned();
    let manifest = discovered.source().clone();
    let mut diagnostics = discovery
        .diagnostics()
        .iter()
        .map(recite_config::DiscoveryDiagnostic::as_core_diagnostic)
        .collect::<Vec<_>>();

    let documents = match discovery.files() {
        Ok(files) => files.documents(),
        Err(incomplete) => {
            diagnostics.extend(
                validate_sources(incomplete.into_readable().documents(), None, false)
                    .map_err(|message| ProjectBuildPreparationError::Authoring { message })?,
            );
            sort_diagnostics(&mut diagnostics);
            return Ok(ProjectBuildPreparation::Rejected { diagnostics });
        }
    };

    let (schema, schema_key) = match discovered.load_schema().map_err(schema_failure)? {
        Some(loaded) => {
            let key = loaded.key().clone();
            let path = loaded.path().to_owned();
            let loaded = loaded.into_report();
            if !loaded.diagnostics.is_empty() {
                diagnostics.extend(loaded.diagnostics);
                sort_diagnostics(&mut diagnostics);
                return Ok(ProjectBuildPreparation::Rejected { diagnostics });
            }
            let schema = loaded
                .schema
                .ok_or(ProjectBuildPreparationError::SchemaWithoutModel { path })?;
            (Some(schema), Some(key))
        }
        None => (None, None),
    };

    diagnostics.extend(recite_core::project::validate_project_manifest_source(
        &manifest,
        schema.as_ref(),
    ));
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
        let validation = match check {
            SourceCheck::BeforeBuild => recite_compiler::compile::validate_build_request(&build),
            SourceCheck::ByBuild => Vec::new(),
        };
        captured = Some(build);
        if !validation.is_empty() {
            // Preserve the authoring diagnostic boundary for malformed sources.
            diagnostics.extend(
                validate_sources(documents, schema.as_ref(), true)
                    .map_err(|message| ProjectBuildPreparationError::Authoring { message })?,
            );
        }
    } else if unchanged.is_none() {
        diagnostics.extend(
            validate_sources(documents, schema.as_ref(), true)
                .map_err(|message| ProjectBuildPreparationError::Authoring { message })?,
        );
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

fn validate_sources(
    documents: &[recite_config::DiscoveredDocument],
    schema: Option<&ProjectSchema>,
    project_complete: bool,
) -> Result<Vec<Diagnostic>, String> {
    let mut kernel = match schema {
        Some(schema) => match AuthoringKernel::with_schema(schema.clone()) {
            Ok(kernel) => kernel,
            Err(recite_compiler::authoring::AuthoringError::InvalidSchema { diagnostics }) => {
                return Ok(diagnostics);
            }
            Err(error) => return Err(error.to_string()),
        },
        None if project_complete => AuthoringKernel::new(),
        // The schema is loaded only once every source can be read.
        None => AuthoringKernel::with_unavailable_schema(),
    };
    let saved = documents.iter().map(|document| {
        recite_compiler::authoring::SavedDocument::from_shared(
            document.key().clone(),
            std::sync::Arc::from(document.text()),
        )
    });
    let request = AuthoringRequest::new(SnapshotGeneration::initial(), saved, std::iter::empty());
    if project_complete {
        kernel.apply(request)
    } else {
        kernel.apply_with_incomplete_project(request)
    }
    .map_err(|error| error.to_string())?;
    Ok(kernel.snapshot().diagnostics().iter().cloned().collect())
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
