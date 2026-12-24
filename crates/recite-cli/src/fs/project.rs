use std::path::Path;

use recite_compiler::authoring::{
    AuthoringKernel, AuthoringRequest, AuthoringSnapshot, CancellationToken, FixtureSource,
    SavedDocument, SnapshotGeneration,
};
use recite_config::{Incomplete, ProjectDiscoveryReport, ProjectManifest, discover_project};
use recite_core::{
    Diagnostic,
    compiled::SchemaFingerprint,
    diagnostic_contracts::{arguments, freshness::STALE_BINDINGS},
    project::{ProjectManifestSource, validate_project_manifest_source},
    schema::ProjectSchema,
};

use recite_fixture::{FixtureLoadError, RuntimeFixture};

use super::project_freshness::validate_project_asset_freshness;
use crate::error::CliError;
use crate::schema_bindings::BindingsFile;

pub(crate) fn validate_project(project_root: &Path) -> Result<Vec<Diagnostic>, CliError> {
    validate_project_with_mode(project_root, ProjectValidationMode::Authoring)
}

pub(crate) fn check_fresh(project_root: &Path) -> Result<Vec<Diagnostic>, CliError> {
    validate_project_with_mode(project_root, ProjectValidationMode::FreshnessOnly)
}

#[derive(Clone, Copy)]
enum ProjectValidationMode {
    Authoring,
    FreshnessOnly,
}

enum ProjectSchemaState {
    Absent,
    /// The project names one that couldn't be loaded.
    Unavailable,
    Loaded(Box<ProjectSchema>),
}

impl ProjectSchemaState {
    fn loaded(&self) -> Option<&ProjectSchema> {
        match self {
            Self::Loaded(schema) => Some(schema),
            Self::Absent | Self::Unavailable => None,
        }
    }
}

fn validate_project_with_mode(
    project_root: &Path,
    mode: ProjectValidationMode,
) -> Result<Vec<Diagnostic>, CliError> {
    let report = match discover_project(project_root) {
        Ok(report) => report,
        Err(recite_config::ProjectDiscoveryError::Malformed { diagnostics, .. }) => {
            return Ok(diagnostics);
        }
        Err(source) => return Ok(vec![source.as_core_diagnostic()]),
    };
    let discovered = report.manifest();
    let project_root = discovered.project_root().to_owned();
    let manifest_source = discovered.source();
    let mut diagnostics = report
        .diagnostics()
        .iter()
        .map(recite_config::DiscoveryDiagnostic::as_core_diagnostic)
        .collect::<Vec<_>>();

    let schema = match discovered
        .load_schema()
        .map_err(|source| CliError::ProjectSchema { source })?
        .map(|loaded| loaded.into_report().into_result())
    {
        Some(Ok((schema, warnings))) => {
            diagnostics.extend(warnings);
            ProjectSchemaState::Loaded(Box::new(schema))
        }
        Some(Err(problems)) => {
            diagnostics.extend(problems);
            ProjectSchemaState::Unavailable
        }
        None => ProjectSchemaState::Absent,
    };
    diagnostics.extend(validate_project_manifest_source(
        manifest_source,
        schema.loaded(),
    ));

    if matches!(mode, ProjectValidationMode::Authoring) {
        diagnostics.extend(validate_project_sources(&report, &schema)?);
    }

    let current_schema = match &schema {
        ProjectSchemaState::Loaded(schema) => Some(schema.canonical_fingerprint()),
        ProjectSchemaState::Absent => Some(SchemaFingerprint::NoSchema),
        ProjectSchemaState::Unavailable => None,
    };
    diagnostics.extend(validate_project_asset_freshness(
        &project_root,
        manifest_source,
        current_schema.as_ref(),
    )?);
    if let Some(schema) = schema.loaded() {
        for file in crate::schema_bindings::files(discovered, schema)? {
            if !file.is_current() {
                diagnostics.push(stale_bindings(manifest_source, &file));
            }
        }
    }

    Ok(diagnostics)
}

fn stale_bindings(manifest: &ProjectManifestSource, file: &BindingsFile) -> Diagnostic {
    let path = file.declared();
    STALE_BINDINGS
        .error(
            format!("'{path}' doesn't match the schema"),
            manifest.key_span(&file.setting()),
            arguments::Path {
                path: path.to_owned(),
            },
        )
        .with_registered_remediation_help()
}

fn validate_project_sources(
    report: &ProjectDiscoveryReport,
    schema: &ProjectSchemaState,
) -> Result<Vec<Diagnostic>, CliError> {
    let files = report.files();
    let complete = files.is_ok();
    let saved_documents = files
        .unwrap_or_else(Incomplete::into_readable)
        .documents()
        .iter()
        .map(|document| SavedDocument::new(document.key().clone(), document.text().to_owned()));
    let mut kernel = match schema {
        ProjectSchemaState::Loaded(schema) => {
            match AuthoringKernel::with_schema(schema.as_ref().clone()) {
                Ok(kernel) => kernel,
                Err(recite_compiler::authoring::AuthoringError::InvalidSchema { diagnostics }) => {
                    return Ok(diagnostics);
                }
                Err(error) => {
                    return Err(CliError::Compile(
                        recite_compiler::compile::CompileError::InvalidValidatedInput(
                            error.to_string(),
                        ),
                    ));
                }
            }
        }
        ProjectSchemaState::Absent => AuthoringKernel::new(),
        ProjectSchemaState::Unavailable => AuthoringKernel::with_unavailable_schema(),
    };
    let request = AuthoringRequest::new(
        SnapshotGeneration::initial(),
        saved_documents,
        std::iter::empty(),
    );
    if complete {
        kernel.apply(request)
    } else {
        kernel.apply_with_incomplete_project(request)
    }
    .map_err(|error| {
        CliError::Compile(
            recite_compiler::compile::CompileError::InvalidValidatedInput(format!(
                "authoring kernel rejected initial project request: {error}"
            )),
        )
    })?;

    let mut diagnostics = kernel
        .snapshot()
        .diagnostics()
        .iter()
        .cloned()
        .collect::<Vec<_>>();
    diagnostics.extend(validate_project_fixtures(
        report.manifest(),
        kernel.snapshot(),
    )?);
    Ok(diagnostics)
}

fn validate_project_fixtures(
    manifest: &ProjectManifest,
    dialogue: &AuthoringSnapshot,
) -> Result<Vec<Diagnostic>, CliError> {
    let mut diagnostics = Vec::new();
    let fixtures = manifest.find_fixtures().unwrap_or_else(|incomplete| {
        diagnostics = incomplete.diagnostics();
        incomplete.into_readable()
    });
    let control = CancellationToken::new();
    let dialogue = dialogue.query(&control);
    let mut checker = dialogue.fixture_checker();
    let scenes = &manifest.source().manifest().scenes;
    for file in fixtures {
        let key = file.key().as_str();
        let path = file.path();
        let text = match recite_core::read_text(path) {
            Ok(text) => text,
            Err(source) => {
                let path = path.to_owned();
                diagnostics.push(FixtureLoadError::Read { path, source }.diagnostic(key, ""));
                continue;
            }
        };
        if let Err(error) = RuntimeFixture::parse(path, &text) {
            diagnostics.push(error.diagnostic(key, &text));
        }
        if let Some(checker) = &mut checker {
            diagnostics.extend(checker.check(key, &FixtureSource::read(text), scenes));
        }
    }
    Ok(diagnostics)
}
