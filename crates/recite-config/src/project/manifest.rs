use std::path::{Path, PathBuf};

use recite_core::project::{ProjectFormat, ProjectManifestSource};

use super::diagnostics::{DiscoveryDiagnostic, ProjectDiscoveryError};
use super::enumerate::{Coverage, DiscoveredDocument, DiscoveredRoot, is_excluded_relative};
use super::glob::GlobPattern;
use super::project_relative_key;
use super::selection::{
    CATALOG_SUFFIX, DiscoveredFile, FIXTURE_SUFFIX, enumerate_selected, literal_base, selects,
};

#[path = "manifest_discovery.rs"]
mod discovery;
#[path = "manifest_search.rs"]
mod search;

pub const PROJECT_MANIFEST_FILE: &str = "recite.project.toml";
pub const PROJECT_MANIFEST_FORMAT_VERSION: u32 = 1;

/// Shared project manifest plus its canonical filesystem interpretation.
#[derive(Clone, Debug)]
pub struct ProjectManifest {
    project_root: PathBuf,
    manifest_path: PathBuf,
    source: ProjectManifestSource,
    roots: Vec<DiscoveredRoot>,
    excludes: Vec<String>,
    exclude_patterns: Vec<GlobPattern>,
    catalogs: Vec<(String, GlobPattern)>,
    fixtures: Vec<(String, GlobPattern)>,
}

impl ProjectManifest {
    #[must_use]
    pub fn project_root(&self) -> &Path {
        &self.project_root
    }

    #[must_use]
    pub fn manifest_path(&self) -> &Path {
        &self.manifest_path
    }

    #[must_use]
    pub fn source(&self) -> &ProjectManifestSource {
        &self.source
    }

    #[must_use]
    pub fn roots(&self) -> &[DiscoveredRoot] {
        &self.roots
    }

    #[must_use]
    pub fn excludes(&self) -> &[String] {
        &self.excludes
    }

    /// Normalized `[discovery].catalogs` globs in declaration order.
    #[must_use]
    pub fn catalogs(&self) -> Vec<&str> {
        self.catalogs
            .iter()
            .map(|(pattern, _)| pattern.as_str())
            .collect()
    }

    /// Whether discovery skips this project-relative key: a built-in excluded name or a
    /// configured `excludes` pattern. Source roots do not affect the answer.
    #[must_use]
    pub fn is_excluded(&self, relative: &str) -> bool {
        is_excluded_relative(relative, &self.exclude_patterns)
    }

    /// Re-enumerates the catalogues these globs select now, sorted by key.
    ///
    /// Editors call this when an operation needs catalogues, so a catalogue
    /// added after discovery is not missed. Diagnostics mean the selection may
    /// be incomplete.
    #[must_use]
    pub fn discover_catalogs(&self) -> (Vec<DiscoveredFile>, Vec<DiscoveryDiagnostic>) {
        let mut diagnostics = Vec::new();
        let catalogs = enumerate_selected(
            &self.project_root,
            &self.catalogs,
            CATALOG_SUFFIX,
            &self.exclude_patterns,
            &mut diagnostics,
        );
        (catalogs, diagnostics)
    }

    /// Enumerates the runtime fixtures `[discovery].fixtures` selects now, sorted by key.
    /// Diagnostics mean the selection may be incomplete.
    #[must_use]
    pub fn discover_fixtures(&self) -> (Vec<DiscoveredFile>, Vec<DiscoveryDiagnostic>) {
        let mut diagnostics = Vec::new();
        let fixtures = enumerate_selected(
            &self.project_root,
            &self.fixtures,
            FIXTURE_SUFFIX,
            &self.exclude_patterns,
            &mut diagnostics,
        );
        (fixtures, diagnostics)
    }

    /// The folder each `[discovery].fixtures` pattern looks under, in declaration order.
    #[must_use]
    pub fn fixture_folders(&self) -> Vec<String> {
        self.fixtures
            .iter()
            .map(|(pattern, _)| {
                literal_base(pattern.rsplit_once('/').map_or("", |(folder, _)| folder))
            })
            .collect()
    }

    /// The project-relative key of a canonical path `[discovery].fixtures` selects, whether or not
    /// the file has been saved yet.
    #[must_use]
    pub fn fixture_key(&self, path: &Path) -> Option<String> {
        let relative = project_relative_key(&self.project_root, path)?;
        self.fixtures
            .iter()
            .any(|(_, pattern)| selects(pattern, FIXTURE_SUFFIX, &self.exclude_patterns, &relative))
            .then_some(relative)
    }

    /// Whether a canonical path is an eligible source path under this
    /// manifest's built-in and configured exclusion rules.
    #[must_use]
    pub fn allows_path(&self, path: &Path) -> bool {
        self.allows_event_path(path)
            && path
                .file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.ends_with(".recite"))
    }

    /// Whether a watcher event is inside a configured root and not excluded.
    /// Unlike [`Self::allows_path`], this also accepts directories and missing
    /// paths so delete/rename events can wake a rebuild.
    #[must_use]
    pub fn allows_event_path(&self, path: &Path) -> bool {
        let Ok(relative) = path.strip_prefix(&self.project_root) else {
            return false;
        };
        let relative = relative.to_string_lossy().replace('\\', "/");
        !relative.is_empty()
            && !self.is_excluded(&relative)
            && self
                .roots
                .iter()
                .any(|root| path.starts_with(root.path()) || root.path().starts_with(path))
    }
}

/// Deterministic project source index. Valid documents survive independent
/// coverage failures so an LSP can remain useful while publishing diagnostics.
#[derive(Clone, Debug)]
pub struct ProjectDiscoveryReport {
    manifest: ProjectManifest,
    documents: Vec<DiscoveredDocument>,
    catalogs: Vec<DiscoveredFile>,
    diagnostics: Vec<DiscoveryDiagnostic>,
    coverage: Coverage,
}

impl ProjectDiscoveryReport {
    #[must_use]
    pub fn manifest(&self) -> &ProjectManifest {
        &self.manifest
    }

    #[must_use]
    pub fn documents(&self) -> &[DiscoveredDocument] {
        &self.documents
    }

    /// Dialogue PO catalogues selected by `[discovery].catalogs`, sorted by
    /// key. Callers read their text when an operation needs it.
    #[must_use]
    pub fn catalogs(&self) -> &[DiscoveredFile] {
        &self.catalogs
    }

    #[must_use]
    pub fn diagnostics(&self) -> &[DiscoveryDiagnostic] {
        &self.diagnostics
    }

    #[must_use]
    pub const fn coverage(&self) -> Coverage {
        self.coverage
    }

    #[must_use]
    pub const fn is_complete(&self) -> bool {
        self.coverage.is_complete()
    }
}

/// Find and index the first `recite.project.toml` at or above an invocation
/// path. A malformed first manifest is an error; discovery never falls through
/// to a parent project after finding one.
pub fn discover_project(
    path: impl AsRef<Path>,
) -> Result<ProjectDiscoveryReport, ProjectDiscoveryError> {
    discovery::discover_project(path)
}

/// The directory of the first `recite.project.toml` at or above `path`, found without reading
/// the manifest or the project's files.
///
/// # Errors
/// When no manifest is found, or the search can't read a directory on the way.
pub fn find_project_root(path: impl AsRef<Path>) -> Result<PathBuf, ProjectDiscoveryError> {
    search::find_manifest(path.as_ref()).map(|(root, _)| root)
}

/// The `[format]` settings for a source at `path`: those of the first `recite.project.toml` at or
/// above it, read without discovering the project's files, or the defaults outside a project.
///
/// # Errors
/// The same manifest errors as [`discover_project`], so tools never fall back to the defaults
/// when a project's settings can't be read.
pub fn project_format(path: impl AsRef<Path>) -> Result<ProjectFormat, ProjectDiscoveryError> {
    discovery::project_format(path.as_ref())
}

#[cfg(feature = "host")]
pub(super) use discovery::discover_source;
