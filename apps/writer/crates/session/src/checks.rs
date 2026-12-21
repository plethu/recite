//! What a project's background checks need: which catalogues to compare the dialogue with, and
//! which release its players' saves come from.
//!
//! The compiler and build crates own both checks, as they do for the command line and the language
//! server.
use recite_compiler::authoring::{TranslationCatalog, untranslated_blocks};
use recite_config::{ProjectDiscoveryReport, ProjectManifest};
use recite_core::Diagnostic;
use recite_core::po::{PoDocument, PoStatusIndex};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::SystemTime;

pub use recite_build::save_impact::{
    BlockImpact, ImpactAnalyzer, ImpactBatch, Interrupted, ProjectImpact, Trigger,
};
pub use recite_compiler::authoring::BuildControl;

/// The manifest as it was when the project was last read.
#[derive(Debug)]
pub struct Configuration(ProjectManifest);

impl PartialEq for Configuration {
    fn eq(&self, other: &Self) -> bool {
        self.root() == other.root() && self.0.source().manifest() == other.0.source().manifest()
    }
}

impl Configuration {
    pub fn capture(report: &ProjectDiscoveryReport) -> Arc<Self> {
        Arc::new(Self(report.manifest().clone()))
    }
    pub fn root(&self) -> &Path {
        self.0.project_root()
    }
    /// Whether the project selects any dialogue catalogues.
    pub fn is_translated(&self) -> bool {
        !self.0.source().manifest().discovery.catalogs.is_empty()
    }
    /// The release players' saves are compared with, as the manifest names it.
    pub fn saves_baseline(&self) -> Option<&str> {
        self.0.source().manifest().saves.baseline.as_deref()
    }
}

/// A catalogue file as last read, so an unchanged one is not parsed again.
struct Read {
    path: PathBuf,
    modified: Option<SystemTime>,
    length: u64,
    /// `None` when it can't be read as a catalogue, which `recite catalog status` explains.
    catalog: Option<TranslationCatalog>,
}

/// The catalogues of the project last checked. One worker owns it.
#[derive(Default)]
pub struct TranslationChecker {
    files: Vec<Read>,
}

impl TranslationChecker {
    /// Blocks of `source` with text its project's catalogues lack, as their files are now.
    pub fn check(
        &mut self,
        configuration: &Configuration,
        key: &str,
        source: &str,
    ) -> Vec<Diagnostic> {
        let (selected, _) = configuration.0.discover_catalogs();
        let mut known = std::mem::take(&mut self.files);
        self.files = selected
            .iter()
            .map(|file| {
                let (modified, length) = std::fs::metadata(file.path())
                    .map_or((None, 0), |data| (data.modified().ok(), data.len()));
                let unchanged = known.iter().position(|read| {
                    read.path == file.path() && read.modified == modified && read.length == length
                });
                unchanged.map_or_else(
                    || Read {
                        path: file.path().to_owned(),
                        modified,
                        length,
                        catalog: read(file.key().as_str(), file.path()),
                    },
                    |index| known.swap_remove(index),
                )
            })
            .collect();
        let catalogs = self.files.iter().filter_map(|read| read.catalog.as_ref());
        untranslated_blocks(key, source, catalogs)
    }
}

fn read(name: &str, path: &Path) -> Option<TranslationCatalog> {
    let document = PoDocument::parse(std::fs::read_to_string(path).ok()?).ok()?;
    Some(TranslationCatalog::new(
        name,
        PoStatusIndex::new(document).ok()?,
    ))
}
