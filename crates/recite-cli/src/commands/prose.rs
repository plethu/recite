//! `prose check`: spelling and grammar in dialogue and choice prose.
//!
//! Each input reads the `[prose]` settings of the nearest project manifest;
//! files outside a project use the defaults. Findings are warnings, so this
//! explicit check is the only command whose exit status they affect.

use std::collections::BTreeMap;
use std::io::Write;
use std::path::{Path, PathBuf};

use recite_config::{ProjectDiscoveryError, discover_project};
use recite_core::Diagnostic;
use recite_core::project::ProjectProse;
use recite_core::schema::ProjectSchema;
use recite_prose::{LoadedProseSettings, ProseEdit, ProseSettings};
use serde::Serialize;

use crate::args::{ProseCheckArgs, ProseCommand};
use crate::diagnostics::{Subject, report_diagnostics, report_success};
use crate::error::CliError;
use crate::fs::{collect_input_files, display_path, paths_or_project_documents};
use crate::i18n::Messages;

mod files;
mod fix;

use fix::FixMode;
pub(crate) use fix::SpellingFix;

pub(super) fn run(
    command: ProseCommand,
    stderr: &mut dyn Write,
    messages: &Messages,
) -> Result<(), CliError> {
    match command {
        ProseCommand::Check(args) => check(&args, stderr, messages),
    }
}

fn check(
    args: &ProseCheckArgs,
    stderr: &mut dyn Write,
    messages: &Messages,
) -> Result<(), CliError> {
    let mut report = check_prose(&args.paths)?;
    if args.fix {
        let mode = if args.dry_run {
            FixMode::DryRun
        } else {
            FixMode::Apply
        };
        report = fix::apply(report, mode, stderr, messages)?;
    }
    if report.diagnostics.is_empty() {
        return report_success(stderr, messages, Subject::Files(report.file_count));
    }
    report_diagnostics(stderr, messages, report.diagnostics.iter())?;
    Err(CliError::Diagnostics)
}

/// A diagnostic, by its place in the same report's `diagnostics`.
#[derive(Clone, Copy, Debug, Serialize)]
#[serde(transparent)]
pub(crate) struct DiagnosticIndex(usize);

/// Prose diagnostics for a set of inputs, with the fixes each one offers.
pub(crate) struct ProseReport {
    pub(crate) file_count: usize,
    /// Setup errors first, then findings in file and source order.
    pub(crate) diagnostics: Vec<Diagnostic>,
    /// The diagnostic, file and edit of every offered fix.
    pub(crate) fixes: Vec<(DiagnosticIndex, String, ProseEdit)>,
    /// Spelling findings with exactly one suggestion, which `--fix` applies.
    pub(crate) unambiguous: Vec<SpellingFix>,
}

pub(crate) fn check_prose(paths: &[PathBuf]) -> Result<ProseReport, CliError> {
    let files = collect_input_files(&paths_or_project_documents(paths)?)?;
    let mut projects = BTreeMap::<PathBuf, Option<Project>>::new();
    let mut loaded = BTreeMap::<ProjectKey, Result<LoadedProseSettings, Vec<Diagnostic>>>::new();
    let mut setup = Vec::new();
    let mut checked_files = Vec::new();
    // Checking in order would stop here, after reporting any earlier file's read error.
    let mut discovery_error = None;
    for file in &files {
        let directory = file.parent().map_or_else(PathBuf::new, Path::to_path_buf);
        if !projects.contains_key(&directory) {
            match project_for(&directory) {
                Ok(project) => projects.insert(directory.clone(), project),
                Err(error) => {
                    discovery_error = Some(error);
                    break;
                }
            };
        }
        let project = projects.get(&directory).and_then(Option::as_ref);
        let key = project.map(|project| project.manifest_path.clone());
        match loaded
            .entry(key.clone())
            .or_insert_with(|| settings_for(project))
        {
            Ok(_) => checked_files.push((file, key)),
            Err(diagnostics) => {
                for diagnostic in diagnostics.iter() {
                    if !setup.contains(diagnostic) {
                        setup.push(diagnostic.clone());
                    }
                }
            }
        }
    }
    let inputs: Vec<Input<'_>> = checked_files
        .into_iter()
        .filter_map(|(file, project)| {
            let settings = loaded.get(&project)?.as_ref().ok()?;
            Some(Input {
                file,
                project,
                settings,
            })
        })
        .collect();
    let projects_checked = loaded.values().filter(|loaded| loaded.is_ok()).count();
    let checked = files::check(&inputs, projects_checked)?;
    if let Some(error) = discovery_error {
        return Err(error);
    }
    let mut diagnostics = setup;
    let mut fixes = Vec::new();
    let mut unambiguous = Vec::new();
    for checked in checked {
        unambiguous.extend(checked.unambiguous);
        for finding in checked.findings {
            let index = DiagnosticIndex(diagnostics.len());
            fixes.extend(
                finding
                    .fixes
                    .iter()
                    .map(|fix| (index, checked.path.clone(), fix.clone())),
            );
            diagnostics.push(finding.diagnostic);
        }
    }
    Ok(ProseReport {
        file_count: files.len(),
        diagnostics,
        fixes,
        unambiguous,
    })
}

/// The manifest of the project whose `[prose]` settings apply; `None` outside a project.
type ProjectKey = Option<PathBuf>;

/// A file to check, the project it belongs to and that project's settings.
struct Input<'a> {
    file: &'a Path,
    project: ProjectKey,
    settings: &'a LoadedProseSettings,
}

struct Project {
    root: PathBuf,
    manifest_path: PathBuf,
    prose: ProjectProse,
    /// The declared schema, for its speaker names. One that fails to load leaves the names out;
    /// validation reports why.
    schema: Option<ProjectSchema>,
}

fn project_for(directory: &Path) -> Result<Option<Project>, CliError> {
    let start = if directory.as_os_str().is_empty() {
        Path::new(".")
    } else {
        directory
    };
    match discover_project(start) {
        Ok(report) => {
            let manifest = report.manifest();
            let schema = manifest
                .load_schema()
                .ok()
                .flatten()
                .and_then(|loaded| loaded.into_report().schema);
            Ok(Some(Project {
                root: manifest.project_root().to_owned(),
                manifest_path: manifest.manifest_path().to_owned(),
                prose: manifest.source().manifest().prose.clone(),
                schema,
            }))
        }
        Err(ProjectDiscoveryError::NotFound { .. }) => Ok(None),
        Err(source) => Err(CliError::ProjectDiscovery { source }),
    }
}

fn settings_for(project: Option<&Project>) -> Result<LoadedProseSettings, Vec<Diagnostic>> {
    let (settings, manifest) = match project {
        Some(project) => (
            ProseSettings::from_project(&project.root, &project.prose, project.schema.as_ref()),
            display_path(&project.manifest_path),
        ),
        None => (Ok(ProseSettings::default()), String::new()),
    };
    settings
        .and_then(LoadedProseSettings::load)
        .map_err(|error| {
            let file = if manifest.is_empty() {
                recite_config::PROJECT_MANIFEST_FILE
            } else {
                &manifest
            };
            vec![error.diagnostic(file)]
        })
}
