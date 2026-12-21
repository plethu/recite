//! Needs a full project build, so hosts run it on a worker after a save, never per keystroke.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;

use recite_core::Diagnostic;

mod analysis;
pub use analysis::{ImpactAnalyzer, Interrupted};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Trigger {
    Saved,
    Opened,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ProjectImpact {
    pub root: PathBuf,
    pub sources: BTreeMap<PathBuf, Vec<BlockImpact>>,
    pub manifest: Option<ManifestImpact>,
}

/// `block` outlives the diagnostic's span once the host's text is edited.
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

#[derive(Debug, Default)]
pub struct ImpactBatch {
    pub projects: Vec<ProjectImpact>,
    pub warnings: Vec<String>,
}
