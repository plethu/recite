//! The sources and catalogues a project-wide edit reads and writes, keyed as the authoring kernel
//! sees them.

use std::collections::BTreeMap;
use std::io::Write;
use std::path::{Path, PathBuf};

use recite_compiler::authoring::SavedDocument;
use recite_config::{ProjectDiscoveryError, discover_project};
use recite_core::DocumentKey;

use crate::diagnostics::report_diagnostics;
use crate::error::CliError;
use crate::fs::{collect_input_files, display_path};
use crate::i18n::Messages;

/// Every source and catalogue the edit reads, keyed relative to their
/// common directory so keys stay valid and unique.
pub(super) struct EditProject {
    pub(super) sources: BTreeMap<DocumentKey, (PathBuf, String)>,
    pub(super) catalogs: BTreeMap<DocumentKey, (PathBuf, String)>,
    /// The project the sources came from, when they came from one.
    pub(super) report: Option<recite_config::ProjectDiscoveryReport>,
}

impl EditProject {
    /// Reads the sources at `paths`, or with none the project here, and its catalogues with
    /// `extra_catalogs`. A project whose discovery is incomplete is refused with diagnostics, since
    /// a file it missed could use the name an edit introduces.
    pub(super) fn load(
        paths: &[PathBuf],
        extra_catalogs: &[PathBuf],
        stderr: &mut dyn Write,
        messages: &Messages,
    ) -> Result<Self, CliError> {
        let start = paths
            .first()
            .cloned()
            .map_or_else(std::env::current_dir, Ok)
            .map_err(CliError::Io)?;
        let report = match discover_project(&start) {
            Ok(report) => Some(report),
            Err(ProjectDiscoveryError::NotFound { .. }) if !paths.is_empty() => None,
            Err(source) => return Err(CliError::ProjectDiscovery { source }),
        };
        // A partial walk could hide a header or catalogue using the new ID.
        if let Some(report) = &report
            && !report.is_complete()
        {
            let diagnostics = report
                .diagnostics()
                .iter()
                .map(recite_config::DiscoveryDiagnostic::as_core_diagnostic)
                .collect::<Vec<_>>();
            report_diagnostics(stderr, messages, diagnostics.iter())?;
            return Err(CliError::Diagnostics);
        }

        let source_paths = if paths.is_empty() {
            report
                .iter()
                .flat_map(|report| report.documents())
                .map(|document| document.path().to_owned())
                .collect()
        } else {
            collect_input_files(paths)?
        };
        if source_paths.is_empty() {
            return Err(CliError::NoInputs);
        }
        let mut catalog_paths = report
            .iter()
            .flat_map(|report| report.catalogs())
            .map(|catalog| catalog.path().to_owned())
            .collect::<Vec<_>>();
        catalog_paths.extend(extra_catalogs.iter().cloned());

        let sources = canonical(source_paths)?;
        let catalogs = canonical(catalog_paths)?;
        let root = common_directory(sources.iter().chain(&catalogs));
        Ok(Self {
            sources: keyed(&root, sources)?,
            catalogs: keyed(&root, catalogs)?,
            report,
        })
    }

    pub(super) fn saved(
        &self,
        documents: &BTreeMap<DocumentKey, (PathBuf, String)>,
    ) -> Vec<SavedDocument> {
        documents
            .iter()
            .map(|(key, (_, text))| SavedDocument::new(key.clone(), text.clone()))
            .collect()
    }

    pub(super) fn path(&self, key: &DocumentKey) -> Option<&Path> {
        self.sources
            .get(key)
            .or_else(|| self.catalogs.get(key))
            .map(|(path, _)| path.as_path())
    }

    pub(super) fn display(&self, key: &DocumentKey) -> String {
        self.path(key)
            .map_or_else(|| key.as_str().to_owned(), display_path)
    }
}

fn canonical(paths: Vec<PathBuf>) -> Result<Vec<PathBuf>, CliError> {
    let mut canonical = paths
        .into_iter()
        .map(|path| std::fs::canonicalize(&path).map_err(|source| CliError::Read { path, source }))
        .collect::<Result<Vec<_>, _>>()?;
    canonical.sort();
    canonical.dedup();
    Ok(canonical)
}

fn common_directory<'a>(paths: impl Iterator<Item = &'a PathBuf>) -> PathBuf {
    paths
        .filter_map(|path| path.parent().map(Path::to_owned))
        .reduce(|left, right| {
            left.components()
                .zip(right.components())
                .take_while(|(left, right)| left == right)
                .map(|(component, _)| component.as_os_str())
                .collect()
        })
        .unwrap_or_default()
}

fn keyed(
    root: &Path,
    paths: Vec<PathBuf>,
) -> Result<BTreeMap<DocumentKey, (PathBuf, String)>, CliError> {
    let mut documents = BTreeMap::new();
    for path in paths {
        let text = std::fs::read_to_string(&path).map_err(|source| CliError::Read {
            path: path.clone(),
            source,
        })?;
        let relative = path
            .strip_prefix(root)
            .map_or_else(|_| display_path(&path), display_path);
        let key = DocumentKey::new(relative).map_err(|error| CliError::Read {
            path: path.clone(),
            source: std::io::Error::new(std::io::ErrorKind::InvalidInput, error),
        })?;
        documents.insert(key, (path, text));
    }
    Ok(documents)
}
