//! The discovered project files that catalogue and recording commands read.

use std::collections::BTreeSet;
use std::io::Write;
use std::path::{Path, PathBuf};

use recite_compiler::compile::{CompileInput, CompileRequest};
use recite_config::{DeclaredSchema, ProjectDiscoveryReport, discover_project};
use recite_core::compiled::CompiledDialogue;
use recite_core::markup::DeclaredTags;
use recite_core::po::PoDocument;
use recite_core::project::ProjectScene;
use recite_core::schema::ProjectSchema;
use recite_core::{Diagnostic, DiagnosticSeverity};

use crate::diagnostics::report_diagnostics;
use crate::error::{CliError, LocalisationError};
use crate::fs::{compile_options, display_path};
use crate::i18n::Messages;

/// One dialogue PO catalogue as read from disk.
pub(super) struct CatalogFile {
    /// Project-relative path where possible, used in every message and report.
    pub(super) display: String,
    pub(super) path: PathBuf,
    pub(super) source: String,
    pub(super) document: PoDocument,
}

impl CatalogFile {
    /// The catalogue's `Language` header, if it names one.
    pub(super) fn locale(&self) -> Option<String> {
        self.document.language().map(str::to_owned)
    }
}

/// A completely discovered project: sources, schema, catalogues and recording settings.
pub(super) struct ProjectFiles {
    pub(super) root: PathBuf,
    pub(super) schema: Option<ProjectSchema>,
    /// Where the schema the manifest names was read from.
    pub(super) schema_text: Option<String>,
    pub(super) schema_path: Option<PathBuf>,
    pub(super) documents: Vec<(String, String)>,
    pub(super) direction: Vec<String>,
    /// The language `[prose]` checks the source in, when the manifest names one.
    pub(super) source_language: Option<String>,
    pub(super) scenes: Vec<ProjectScene>,
    pub(super) catalogs: Vec<CatalogFile>,
}

impl ProjectFiles {
    /// Discover the project, refusing partial coverage, an invalid schema or a malformed
    /// catalogue. `extra_catalogs` adds catalogues beyond `[discovery].catalogs`.
    pub(super) fn load(
        project_root: &Path,
        extra_catalogs: &[PathBuf],
        stderr: &mut dyn Write,
        messages: &Messages,
    ) -> Result<Self, CliError> {
        Self::load_reporting(project_root, extra_catalogs, |diagnostics| {
            report_diagnostics(stderr, messages, diagnostics.iter()).map(|_| ())
        })
    }

    pub(super) fn load_reporting(
        project_root: &Path,
        extra_catalogs: &[PathBuf],
        report_diagnostics: impl FnMut(&[Diagnostic]) -> Result<(), CliError>,
    ) -> Result<Self, CliError> {
        let report = discover_project(project_root)
            .map_err(|source| CliError::ProjectDiscovery { source })?;
        Self::from_report_reporting(&report, extra_catalogs, report_diagnostics)
    }

    /// The files of a project already discovered, with the same refusals as [`Self::load`].
    pub(super) fn from_report(
        report: &ProjectDiscoveryReport,
        extra_catalogs: &[PathBuf],
        stderr: &mut dyn Write,
        messages: &Messages,
    ) -> Result<Self, CliError> {
        Self::from_report_reporting(report, extra_catalogs, |diagnostics| {
            report_diagnostics(stderr, messages, diagnostics.iter()).map(|_| ())
        })
    }

    pub(super) fn from_report_reporting(
        report: &ProjectDiscoveryReport,
        extra_catalogs: &[PathBuf],
        mut report_diagnostics: impl FnMut(&[Diagnostic]) -> Result<(), CliError>,
    ) -> Result<Self, CliError> {
        // A partial source walk would report present entries as removed.
        let files = report.files()?;
        let manifest = report.manifest();
        let root = manifest.project_root().to_owned();
        let check = report
            .check()
            .map_err(|source| CliError::ProjectSchema { source })?;
        let schema_text = check.schema_text().map(str::to_owned);
        let schema_path = check.schema_path().map(Path::to_owned);
        let (schema, mut diagnostics) = check.into_parts();
        let schema = match schema {
            DeclaredSchema::Absent => None,
            DeclaredSchema::Loaded(schema) => Some(*schema),
            DeclaredSchema::Invalid => {
                report_diagnostics(&diagnostics)?;
                return Err(CliError::Diagnostics);
            }
        };
        // Keep the schema and warnings available to commands that only use part of the manifest.
        diagnostics.retain(|diagnostic| diagnostic.severity == DiagnosticSeverity::Warning);
        report_diagnostics(&diagnostics)?;
        let documents = files
            .documents()
            .iter()
            .map(|document| {
                (
                    document.key().as_str().to_owned(),
                    document.text().to_owned(),
                )
            })
            .collect();
        let direction = manifest.source().manifest().recording.direction.clone();
        let source_language = manifest.source().manifest().prose.language.clone();
        let scenes = manifest.source().manifest().scenes.clone();

        let mut paths = files
            .catalogs()
            .iter()
            .map(|catalog| catalog.path().to_owned())
            .collect::<Vec<_>>();
        paths.extend(extra_catalogs.iter().cloned());
        let tags = schema.as_ref().map(DeclaredTags::from).unwrap_or_default();
        let mut seen = BTreeSet::new();
        let mut catalogs = Vec::new();
        for path in paths {
            let path = std::fs::canonicalize(&path).map_err(|source| CliError::Read {
                path: path.clone(),
                source,
            })?;
            if !seen.insert(path.clone()) {
                continue;
            }
            let source = recite_core::read_text(&path).map_err(|source| CliError::Read {
                path: path.clone(),
                source,
            })?;
            let display = display_path(path.trim_prefix(&root));
            let document = PoDocument::parse_with_tags("<po>", source.clone(), tags.clone())
                .map_err(|error| {
                    CliError::Localisation(LocalisationError::CatalogMalformed {
                        catalog: display.clone(),
                        detail: error.to_string(),
                    })
                })?;
            catalogs.push(CatalogFile {
                display,
                path,
                source,
                document,
            });
        }
        catalogs.sort_by(|left, right| left.display.cmp(&right.display));
        Ok(Self {
            root,
            schema,
            schema_path,
            schema_text,
            documents,
            direction,
            source_language,
            scenes,
            catalogs,
        })
    }

    /// The catalogue of a dialogue language: the first that names it.
    pub(super) fn catalog_for(&self, locale: &str) -> Option<&CatalogFile> {
        self.catalogs
            .iter()
            .find(|catalog| catalog.locale().as_deref() == Some(locale))
    }

    /// The catalogue for a locale, refusing one that no catalogue declares.
    pub(super) fn require_catalog(&self, locale: &str) -> Result<&PoDocument, CliError> {
        self.catalog_for(locale)
            .map(|catalog| &catalog.document)
            .ok_or_else(|| {
                CliError::Localisation(LocalisationError::CatalogLocale {
                    locale: locale.to_owned(),
                })
            })
    }

    /// Compiles the sources against the schema, reporting diagnostics and refusing a project that
    /// doesn't compile.
    pub(super) fn compile(
        &self,
        asset: &str,
        stderr: &mut dyn Write,
        messages: &Messages,
    ) -> Result<CompiledDialogue, CliError> {
        self.compile_reporting(asset, |diagnostics| {
            report_diagnostics(stderr, messages, diagnostics.iter()).map(|_| ())
        })
    }

    pub(super) fn compile_reporting(
        &self,
        asset: &str,
        report_diagnostics: impl FnOnce(&[Diagnostic]) -> Result<(), CliError>,
    ) -> Result<CompiledDialogue, CliError> {
        let options = compile_options(asset, self.schema.as_ref())?;
        let report = CompileRequest::new(self.inputs(), options, self.schema.as_ref()).asset()?;
        report_diagnostics(&report.diagnostics)?;
        Ok(report.asset.ok_or(CliError::Diagnostics)?.dialogue)
    }

    /// Each language a catalogue names, once, in catalogue order.
    pub(super) fn recording_locales(&self) -> Vec<String> {
        let mut locales = Vec::new();
        for locale in self.catalogs.iter().filter_map(CatalogFile::locale) {
            if !locales.contains(&locale) {
                locales.push(locale);
            }
        }
        locales
    }

    /// Compiler inputs keyed by project-relative document key, as Writer keys them.
    pub(super) fn inputs(&self) -> impl Iterator<Item = CompileInput> + '_ {
        self.documents
            .iter()
            .map(|(key, text)| CompileInput::new(key.as_str(), text.as_str()))
    }
}
