//! `catalog status` and `catalog refresh`: dialogue PO catalogues against current source.
//!
//! Both commands extract the project's current template exactly as Writer does and refresh each
//! catalogue in memory with the shared `PoDocument::refreshed` kernel. Status reports what the
//! refreshed catalogue needs from a person; refresh writes it.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Display;
use std::io::Write;
use std::path::{Path, PathBuf};

use recite_compiler::compile::CompileInput;
use recite_compiler::pot::{extract_accepted_pot, extract_pot, extract_pot_with_schema};
use recite_config::ProjectDiscoveryReport;
use recite_core::po::{PoDocument, PoEntry, PoRefreshError, PoReviewState, PotDocument};
use serde_json::json;

use crate::args::{CatalogCommand, CatalogProjectArgs, CatalogStatusArgs, ReportFormat};
use crate::diagnostics::report_diagnostics;
use crate::error::{CliError, LocalisationError};
use crate::fs::write_staged;

use super::project_files::{CatalogFile as Catalog, ProjectFiles};
use crate::i18n::{Messages, MsgId};

mod report;

pub(super) fn run(
    command: CatalogCommand,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
    messages: &Messages,
) -> Result<(), CliError> {
    match command {
        CatalogCommand::Status(args) => status(&args, stdout, stderr, messages),
        CatalogCommand::Refresh(args) => refresh(&args, stderr, messages),
    }
}

/// What a person still has to do for one entry after a refresh.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Attention {
    /// The current source has the entry but the catalogue does not yet.
    Missing,
    Review(PoReviewState),
}

impl Attention {
    pub(super) const fn key(self) -> &'static str {
        match self {
            Self::Missing => "missing",
            Self::Review(PoReviewState::Untranslated) => "untranslated",
            Self::Review(PoReviewState::SourceChanged) => "source_changed",
            Self::Review(PoReviewState::Reviewed) => "reviewed",
            Self::Review(_) => "needs_review",
        }
    }

    pub(super) fn label(self, messages: &Messages) -> String {
        messages.text(match self {
            Self::Missing => MsgId::CliCatalogStateMissing,
            Self::Review(PoReviewState::Untranslated) => MsgId::CliCatalogStateUntranslated,
            Self::Review(PoReviewState::SourceChanged) => MsgId::CliCatalogStateSourceChanged,
            Self::Review(_) => MsgId::CliCatalogStateNeedsReview,
        })
    }
}

struct Project {
    pot: PotDocument,
    template: PoDocument,
    catalogs: Vec<Catalog>,
}

impl Project {
    fn load(
        project_root: &Path,
        extra_catalogs: &[PathBuf],
        stderr: &mut dyn Write,
        messages: &Messages,
    ) -> Result<Self, CliError> {
        let files = ProjectFiles::load(project_root, extra_catalogs, stderr, messages)?;
        Self::from_files(files, stderr, messages)
    }

    fn from_files(
        files: ProjectFiles,
        stderr: &mut dyn Write,
        messages: &Messages,
    ) -> Result<Self, CliError> {
        let extracted = match &files.schema {
            Some(schema) => extract_pot_with_schema(files.inputs(), schema),
            None => extract_pot(files.inputs()),
        };
        report_diagnostics(stderr, messages, extracted.diagnostics.iter())?;
        let pot = extracted.catalog.ok_or(CliError::Diagnostics)?;
        Ok(Self {
            template: template(&pot)?,
            pot,
            catalogs: files.catalogs,
        })
    }
}

fn template(pot: &PotDocument) -> Result<PoDocument, CliError> {
    PoDocument::parse(pot.to_pot_string()).map_err(|error| template_error(&error))
}

fn template_error(error: &impl Display) -> CliError {
    CliError::Localisation(LocalisationError::CatalogMalformed {
        catalog: "POT".to_owned(),
        detail: error.to_string(),
    })
}

/// `document`, read from `catalog`, refreshed against `template`.
fn refreshed(
    catalog: &Catalog,
    document: &PoDocument,
    template: &PoDocument,
) -> Result<PoDocument, CliError> {
    document
        .refreshed(template)
        .map_err(|error| refresh_error(catalog, &error))
}

fn refresh_error(catalog: &Catalog, error: &PoRefreshError) -> CliError {
    CliError::Localisation(LocalisationError::CatalogRefresh {
        catalog: catalog.display.clone(),
        detail: error.to_string(),
    })
}

/// What an entry of a refreshed catalogue needs, given the contexts the catalogue had before.
fn attention(before: &BTreeSet<&str>, context: &str, entry: &PoEntry) -> Attention {
    if before.contains(context) {
        Attention::Review(entry.review_state())
    } else {
        Attention::Missing
    }
}

fn active(document: &PoDocument) -> impl Iterator<Item = (&str, &PoEntry)> {
    document
        .entries()
        .iter()
        .filter(|entry| !entry.is_header() && !entry.is_obsolete())
        .filter_map(|entry| entry.context().map(|context| (context, entry)))
}

pub(super) struct Item {
    pub(super) context: String,
    pub(super) attention: Attention,
    pub(super) reference: Option<String>,
}

pub(super) struct Status {
    pub(super) locale: Option<String>,
    pub(super) refresh_needed: bool,
    pub(super) reviewed: usize,
    pub(super) removed: usize,
    pub(super) items: Vec<Item>,
}

fn catalog_status(project: &Project, catalog: &Catalog) -> Result<Status, CliError> {
    let refreshed = refreshed(catalog, &catalog.document, &project.template)?;
    let before = active(&catalog.document)
        .map(|(context, _)| context)
        .collect::<BTreeSet<_>>();
    let after = active(&refreshed)
        .map(|(context, _)| context)
        .collect::<BTreeSet<_>>();
    let references = project
        .pot
        .entries
        .iter()
        .filter_map(|entry| {
            let reference = entry.reference.as_ref()?;
            Some((
                entry.context.as_str(),
                format!("{}:{}:{}", reference.file, reference.line, reference.column),
            ))
        })
        .collect::<BTreeMap<_, _>>();
    let mut reviewed = 0;
    let mut items = Vec::new();
    for (context, entry) in active(&refreshed) {
        let attention = attention(&before, context, entry);
        if attention == Attention::Review(PoReviewState::Reviewed) {
            reviewed += 1;
            continue;
        }
        let base = base_context(context);
        items.push(Item {
            context: context.to_owned(),
            attention,
            reference: references.get(base).cloned(),
        });
    }
    Ok(Status {
        locale: catalog.locale(),
        refresh_needed: refreshed.source() != catalog.source,
        reviewed,
        removed: before.difference(&after).count(),
        items,
    })
}

/// The line or choice ID an entry's context belongs to: a variant context such as `id&plural`
/// shares its base entry's ID and source location.
fn base_context(context: &str) -> &str {
    context.split_once('&').map_or(context, |(base, _)| base)
}

/// Per catalogue of a discovered project, how many entries for the `wanted` line and choice IDs
/// a translator has to translate or review once it is refreshed. Only those entries are refreshed,
/// so a problem elsewhere in a catalogue, which `catalog status` would stop at, doesn't stop the
/// count. The template comes from `files` alone, which must hold every wanted ID and have been
/// accepted by a build, so they aren't checked again.
pub(super) fn pending(
    discovery: &ProjectDiscoveryReport,
    wanted: &BTreeSet<&str>,
    files: &BTreeSet<&str>,
    stderr: &mut dyn Write,
    messages: &Messages,
) -> Result<Vec<(String, usize)>, CliError> {
    let loaded = ProjectFiles::from_report(discovery, &[], stderr, messages)?;
    let extracted = extract_accepted_pot(
        loaded
            .documents
            .iter()
            .filter(|(path, _)| files.contains(path.as_str()))
            .map(|(path, text)| CompileInput::new(path.as_str(), text.as_str())),
    );
    report_diagnostics(stderr, messages, extracted.diagnostics.iter())?;
    let pot = extracted.catalog.ok_or(CliError::Diagnostics)?;
    let template = template(&pot)?
        .restricted_to(wanted)
        .map_err(|error| template_error(&error))?;
    loaded
        .catalogs
        .iter()
        .map(|catalog| {
            let restricted = catalog
                .document
                .restricted_to(wanted)
                .map_err(|error| refresh_error(catalog, &error))?;
            let refreshed = refreshed(catalog, &restricted, &template)?;
            let before = active(&restricted)
                .map(|(context, _)| context)
                .collect::<BTreeSet<_>>();
            let entries = active(&refreshed)
                .filter(|(context, entry)| {
                    attention(&before, context, entry) != Attention::Review(PoReviewState::Reviewed)
                })
                .count();
            Ok((catalog.display.clone(), entries))
        })
        .collect()
}

fn status(
    args: &CatalogStatusArgs,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
    messages: &Messages,
) -> Result<(), CliError> {
    let project = Project::load(
        &args.project.project_root,
        &args.project.catalogs,
        stderr,
        messages,
    )?;
    if project.catalogs.is_empty() {
        crate::diagnostics::report_note(stderr, messages, &messages.text(MsgId::CliIdsNoCatalogs))?;
    }
    let mut clean = true;
    let mut catalogs = Vec::new();
    for catalog in &project.catalogs {
        let status = catalog_status(&project, catalog)?;
        clean &= status.items.is_empty() && !status.refresh_needed;
        match args.format {
            ReportFormat::Text => report::write_text(stdout, messages, catalog, &status)?,
            ReportFormat::Json => catalogs.push(report::json_status(catalog, &status)),
        }
    }
    if args.format == ReportFormat::Json {
        let document = json!({ "catalogs": catalogs });
        serde_json::to_writer_pretty(&mut *stdout, &document)
            .map_err(|error| CliError::Io(error.into()))?;
        writeln!(stdout)?;
    }
    if args.check && !clean {
        return Err(CliError::Diagnostics);
    }
    Ok(())
}

fn refresh(
    args: &CatalogProjectArgs,
    stderr: &mut dyn Write,
    messages: &Messages,
) -> Result<(), CliError> {
    let project = Project::load(&args.project_root, &args.catalogs, stderr, messages)?;
    if project.catalogs.is_empty() {
        crate::diagnostics::report_note(stderr, messages, &messages.text(MsgId::CliIdsNoCatalogs))?;
    }
    // Every catalogue refreshes in memory before any is written, so one refusal writes nothing.
    let refreshed = project
        .catalogs
        .iter()
        .map(|catalog| {
            Ok((
                catalog,
                refreshed(catalog, &catalog.document, &project.template)?,
            ))
        })
        .collect::<Result<Vec<_>, CliError>>()?;
    for (catalog, document) in refreshed {
        if document.source() == catalog.source {
            writeln!(
                stderr,
                "{}",
                messages.format(
                    MsgId::CliCatalogCurrent,
                    [("catalog", catalog.display.clone())]
                )
            )?;
            continue;
        }
        unchanged_since_read(catalog)?;
        write_staged(&catalog.path, document.source().as_bytes())?;
        writeln!(
            stderr,
            "{}",
            messages.format(
                MsgId::CliCatalogRefreshed,
                [("catalog", catalog.display.clone())]
            )
        )?;
    }
    Ok(())
}

/// Refuse to replace a catalogue that someone saved after it was read.
fn unchanged_since_read(catalog: &Catalog) -> Result<(), CliError> {
    let current = std::fs::read_to_string(&catalog.path).map_err(|source| CliError::Read {
        path: catalog.path.clone(),
        source,
    })?;
    if current == catalog.source {
        Ok(())
    } else {
        Err(CliError::Localisation(LocalisationError::CatalogChanged {
            catalog: catalog.display.clone(),
        }))
    }
}
