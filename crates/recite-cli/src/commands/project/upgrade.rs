//! `project upgrade`: carrying a project across Recite's breaking changes.
//!
//! The authoring kernel plans every migration, so sources and catalogues change exactly as an
//! editor would change them, and nothing is written until all of them have planned. Declarations a
//! migration needs go into `--schema-source`, and the schema the manifest names is exported again
//! from it. The game's own Rust code follows renames in Recite's API.

use std::collections::BTreeMap;
use std::io::Write;
use std::path::{Path, PathBuf};

use recite_compiler::authoring::{
    AuthoringError, MigrationOutcome, ProjectTexts, ProjectUpgrade, ProjectUpgradeError,
    UpgradeSchema, upgrade_project,
};
use recite_config::ProjectDiscoveryReport;
use recite_core::DocumentKey;
use recite_core::schema::{ProjectSchema, SchemaSource, SchemaSourceEditError};

use super::super::project_files::ProjectFiles;
use crate::args::ProjectUpgradeArgs;
use crate::diagnostics::{report_diagnostics, report_note};
use crate::error::{CliError, SchemaSourceRefusal};
use crate::fs::display_path;
use crate::i18n::{Messages, MsgId};

mod argument_names;
mod files;
mod fixtures;
mod host_rust;
mod inputs;
mod recordings;

/// The project's texts keyed as the kernel keys them, with the file each key was read from.
struct KeyedTexts {
    texts: ProjectTexts,
    paths: BTreeMap<DocumentKey, PathBuf>,
}

/// How the run's report is worded.
#[derive(Clone, Copy)]
struct Report<'a> {
    dry_run: bool,
    schema_source: Option<&'a Path>,
}

pub(super) fn run(
    args: &ProjectUpgradeArgs,
    stderr: &mut dyn Write,
    messages: &Messages,
) -> Result<(), CliError> {
    let discovery = recite_config::discover_project(&args.project_root)
        .map_err(|source| CliError::ProjectDiscovery { source })?;
    let project = ProjectFiles::from_report(&discovery, &[], stderr, messages)?;
    let plan = plan_files(
        &project,
        &discovery,
        args.schema_source.clone(),
        stderr,
        messages,
    )?;
    if !args.dry_run {
        plan.write()?;
    }
    plan.report(args.dry_run, true, stderr, messages)
        .map(|_| ())
}

pub(in crate::commands) struct Plan {
    changes: Vec<files::Change>,
    outcomes: Vec<MigrationOutcome>,
    notes: Vec<fixtures::Note>,
    schema_source: Option<PathBuf>,
    changes_build_inputs: bool,
}

pub(in crate::commands) fn plan_files(
    project: &ProjectFiles,
    discovery: &ProjectDiscoveryReport,
    schema_path: Option<PathBuf>,
    stderr: &mut dyn Write,
    messages: &Messages,
) -> Result<Plan, CliError> {
    let schema = match schema_path.as_deref() {
        Some(path) => UpgradeSchema::Editable(Box::new(schema_source(
            path,
            project.schema.as_ref(),
            stderr,
            messages,
        )?)),
        None => project
            .schema
            .clone()
            .map_or(UpgradeSchema::None, |schema| {
                UpgradeSchema::ReadOnly(Box::new(schema))
            }),
    };
    let keyed = keyed_texts(project)?;
    let upgrade = match upgrade_project(keyed.texts.clone(), schema) {
        Ok(upgrade) => upgrade,
        Err(error) => return Err(refusal(error, stderr, messages)?),
    };
    let mut changes = files::changes(
        project,
        &upgrade,
        &keyed,
        schema_path.as_deref(),
        stderr,
        messages,
    )?;
    let changes_build_inputs = keyed.texts.sources != upgrade.texts.sources
        || project
            .schema_path
            .as_ref()
            .is_some_and(|schema| changes.iter().any(|change| change.path() == schema));
    let (fixture_changes, notes) = fixtures::changes(project, discovery, &upgrade, messages)?;
    changes.extend(fixture_changes);
    changes.extend(host_rust::changes(&project.root)?);
    let ProjectUpgrade { outcomes, .. } = upgrade;
    Ok(Plan {
        changes,
        outcomes,
        notes,
        schema_source: schema_path,
        changes_build_inputs,
    })
}

impl Plan {
    pub(in crate::commands) fn changes_build_inputs(&self) -> bool {
        self.changes_build_inputs
    }

    pub(in crate::commands) fn is_empty(&self) -> bool {
        self.changes.is_empty()
    }

    pub(in crate::commands) fn preflight(
        &self,
    ) -> Result<Vec<(PathBuf, same_file::Handle)>, CliError> {
        files::preflight(&self.changes)
    }

    pub(in crate::commands) fn write(&self) -> Result<(), CliError> {
        files::write(&self.changes)
    }

    pub(in crate::commands) fn report(
        &self,
        dry_run: bool,
        report_empty: bool,
        stderr: &mut dyn Write,
        messages: &Messages,
    ) -> Result<bool, CliError> {
        let report = Report {
            dry_run,
            schema_source: self.schema_source.as_deref(),
        };
        let mut reported = false;
        for outcome in &self.outcomes {
            reported |= match outcome {
                MigrationOutcome::Inputs(inputs) => {
                    inputs::report(inputs, report, stderr, messages)?
                }
                MigrationOutcome::ArgumentNames(names) => {
                    argument_names::report(names, report, stderr, messages)?
                }
            };
        }
        reported |= fixtures::report(&self.notes, stderr, messages)?;
        if report_empty && !reported && self.is_empty() {
            writeln!(stderr, "{}", messages.text(MsgId::CliUpgradeNothing))?;
        }
        files::report(&self.changes, dry_run, stderr, messages)?;
        Ok(reported || !self.is_empty())
    }
}

/// The source TOML, once its export is shown to be the schema the project names.
fn schema_source(
    path: &Path,
    project_schema: Option<&ProjectSchema>,
    stderr: &mut dyn Write,
    messages: &Messages,
) -> Result<SchemaSource, CliError> {
    let text = recite_core::read_text(path).map_err(|source| CliError::Read {
        path: path.to_owned(),
        source,
    })?;
    let source = match SchemaSource::load_str(display_path(path), &text).into_result() {
        Ok((source, _warnings)) => source,
        Err(problems) => {
            report_diagnostics(stderr, messages, problems.iter())?;
            return Err(CliError::Diagnostics);
        }
    };
    let Some(project_schema) = project_schema else {
        return Err(CliError::SchemaSource {
            path: path.to_owned(),
            refusal: SchemaSourceRefusal::Unneeded,
        });
    };
    if project_schema.canonical_fingerprint() != source.schema_fingerprint() {
        return Err(CliError::SchemaSource {
            path: path.to_owned(),
            refusal: SchemaSourceRefusal::Mismatch,
        });
    }
    Ok(source)
}

fn keyed_texts(project: &ProjectFiles) -> Result<KeyedTexts, CliError> {
    let keyed = |name: &str, path: PathBuf| {
        DocumentKey::new(name)
            .map(|key| (key, path.clone()))
            .map_err(|error| CliError::Read {
                path,
                source: std::io::Error::new(std::io::ErrorKind::InvalidInput, error),
            })
    };
    let mut texts = ProjectTexts::default();
    let mut paths = BTreeMap::new();
    for (name, text) in &project.documents {
        let (key, path) = keyed(name, project.root.join(name))?;
        paths.insert(key.clone(), path);
        texts.sources.insert(key, text.clone());
    }
    for catalog in &project.catalogs {
        let (key, path) = keyed(&catalog.display, catalog.path.clone())?;
        paths.insert(key.clone(), path);
        texts.catalogs.insert(key, catalog.source.clone());
    }
    Ok(KeyedTexts { texts, paths })
}

/// Reports what stopped the upgrade. Diagnostics are shown as diagnostics; anything else is an
/// error the author can't fix in their files.
fn refusal(
    error: ProjectUpgradeError,
    stderr: &mut dyn Write,
    messages: &Messages,
) -> Result<CliError, CliError> {
    let diagnostics = match &error {
        ProjectUpgradeError::Blocked { diagnostics, .. }
        | ProjectUpgradeError::Invalid { diagnostics }
        | ProjectUpgradeError::Kernel(AuthoringError::InvalidSchema { diagnostics }) => {
            diagnostics.clone()
        }
        ProjectUpgradeError::Schema {
            source: SchemaSourceEditError::Diagnostics(diagnostics),
            ..
        } => diagnostics.clone(),
        _ => return Ok(CliError::Upgrade(error)),
    };
    report_diagnostics(stderr, messages, diagnostics.iter())?;
    if matches!(error, ProjectUpgradeError::Invalid { .. }) {
        report_note(stderr, messages, &messages.text(MsgId::CliUpgradeInvalid))?;
    }
    Ok(CliError::Diagnostics)
}
