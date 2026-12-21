//! Where saves from a project's `[saves] baseline` fall back after its saved
//! sources change.
//!
//! This needs a full project build, which is too slow for keystrokes, so it
//! belongs on a worker after a save. The runtime classifies the save points; this module places
//! them on block headers and the manifest.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;

use recite_core::Diagnostic;

mod analysis;
pub use analysis::{ImpactAnalyzer, Interrupted};

/// Why a project is analyzed.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Trigger {
    /// A file was saved or changed on disk: analyze again.
    Saved,
    /// A file was opened: analyze only a project not yet analyzed.
    Opened,
}

/// The save-impact findings of one project, replacing its previous ones.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ProjectImpact {
    /// Canonical project root.
    pub root: PathBuf,
    /// Findings on block headers, by canonical source path.
    pub sources: BTreeMap<PathBuf, Vec<BlockImpact>>,
    /// Diagnostics for removed blocks, on the manifest.
    pub manifest: Option<ManifestImpact>,
}

/// Why some saves in one block fall back. The block outlives the span in text edited since.
#[derive(Clone, Debug, PartialEq)]
pub struct BlockImpact {
    pub block: String,
    pub diagnostic: Diagnostic,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ManifestImpact {
    pub path: PathBuf,
    pub text: Arc<str>,
    pub diagnostics: Vec<Diagnostic>,
}

/// One worker run: refreshed projects, and why any could not be analyzed.
#[derive(Debug, Default)]
pub struct ImpactBatch {
    pub projects: Vec<ProjectImpact>,
    pub warnings: Vec<String>,
}
