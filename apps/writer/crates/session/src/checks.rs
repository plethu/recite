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
    pub fn is_translated(&self) -> bool {
        !self.0.source().manifest().discovery.catalogs.is_empty()
    }
    pub fn saves_baseline(&self) -> Option<&str> {
        self.0.source().manifest().saves.baseline.as_deref()
    }
}

struct Read {
    path: PathBuf,
    modified: Option<SystemTime>,
    length: u64,
    /// `None` when unreadable; `recite catalog status` says why.
    catalog: Option<TranslationCatalog>,
}

#[derive(Default)]
pub struct TranslationChecker {
    files: Vec<Read>,
}

impl TranslationChecker {
    pub fn check(
        &mut self,
        configuration: &Configuration,
        key: &str,
        source: &str,
    ) -> Vec<Diagnostic> {
        let selected = configuration
            .0
            .find_catalogs()
            .unwrap_or_else(recite_config::Incomplete::into_readable);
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
