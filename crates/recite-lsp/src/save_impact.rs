//! Where saves from a project's `[saves] baseline` fall back after its saved
//! sources change.
//!
//! This needs a full project build, which is too slow for keystrokes, so it
//! runs on its own worker after a save and its findings join the workspace as
//! an update. The classification is the runtime's [`analyze_save_impact_until`];
//! this module only places it on block headers and the manifest.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;

use recite_core::Diagnostic;

#[cfg(feature = "stdio")]
mod analysis;
#[cfg(feature = "stdio")]
pub(crate) use analysis::{ImpactAnalyzer, Interrupted};

/// Why a project is analyzed.
#[cfg(feature = "stdio")]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Trigger {
    /// A file was saved or changed on disk: analyze again.
    Saved,
    /// A file was opened: analyze only a project not yet analyzed.
    Opened,
}

/// The save-impact findings of one project, replacing its previous ones.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct ProjectImpact {
    /// Canonical project root.
    pub(crate) root: PathBuf,
    /// Diagnostics on block headers, by canonical source path.
    pub(crate) sources: BTreeMap<PathBuf, Vec<Diagnostic>>,
    /// Diagnostics for removed blocks, on the manifest.
    pub(crate) manifest: Option<ManifestImpact>,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct ManifestImpact {
    pub(crate) path: PathBuf,
    pub(crate) text: Arc<str>,
    pub(crate) diagnostics: Vec<Diagnostic>,
}

/// One worker run: refreshed projects, and why any could not be analyzed.
#[cfg(feature = "stdio")]
#[derive(Debug, Default)]
pub(crate) struct ImpactBatch {
    pub(crate) projects: Vec<ProjectImpact>,
    pub(crate) warnings: Vec<String>,
}
