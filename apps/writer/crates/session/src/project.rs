//! File ownership for the retained editor.
mod external;
pub use external::{
    ExternalCheck, ExternalComparison, ExternalDecision, ExternalObservation, ExternalResolution,
};
pub mod manifest;
mod recovery;
mod refresh;
mod reload;
pub mod settings;
pub use refresh::{PreparedRefresh, RefreshRequest};
pub use reload::{PreparedReload, ReloadRequest};
mod source_repair;
pub use source_repair::{SourceRepairArtifact, SourceRepairExport};
mod rename;
pub mod save;
mod search;
mod session;
mod sessions;
use crate::recovery::{Recovery, RecoveryStore};
use recite_compiler::authoring::{CancellationToken, WorkControl};
use recite_writer_model::{ProjectContext, Workbench};
pub use session::{DocumentSession, DocumentSessionMut, ProjectDocument, ProjectSession};
pub use sessions::checkpoint::{Checkpoint, ReadyCheckpoint};
pub use sessions::preparing::{PreparedSwitch, SwitchRequest};

use std::path::{Path, PathBuf};

pub use crate::{FileError, read_regular};

/// Which saved state of the project's files something was worked out from.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct SavedRevision(u64);

impl SavedRevision {
    fn advance(&mut self) {
        self.0 += 1;
    }
}

pub struct ProjectFiles {
    pub saving: bool,
    manifest: manifest::ManifestDraft,
    pub watch: Result<crate::external::Watch, String>,
    pub external: Option<external::ExternalComparison>,
    pub rename_review: Option<rename::RenameReview>,
    rename_undo: Vec<rename::RenameUndo>,
    rename_redo: Vec<rename::RenameUndo>,
    pub builds: crate::builds::Builds,
    pub declarations: Option<crate::declarations::Session>,
    pub settings: Option<settings::Session>,
    configuration_change: Option<settings::ConfigurationChange>,
    retained: std::collections::BTreeMap<PathBuf, sessions::Retained>,
    pub paths: Vec<PathBuf>,
    pub current: PathBuf,
    saved: std::sync::Arc<str>,
    root: PathBuf,
    prose: Option<std::sync::Arc<crate::prose::Configuration>>,
    checks: std::sync::Arc<crate::checks::Configuration>,
    /// Counts what has changed in the project's saved files, for checks that read them.
    saves: SavedRevision,
    context: std::sync::Arc<ProjectContext>,
    search: std::sync::Arc<recite_writer_model::SearchIndex>,
    recovery: RecoveryStore,
    names: std::collections::BTreeMap<PathBuf, String>,
}

impl ProjectFiles {
    pub fn open(path: &std::path::Path) -> Result<Self, FileError> {
        Self::open_with_control(path, &CancellationToken::new())
    }

    pub fn workbench(&mut self) -> Result<recite_writer_model::Workbench, FileError> {
        self.workbench_with_control(None, &CancellationToken::new())
    }
}

impl ProjectFiles {
    pub fn root(&self) -> &Path {
        &self.root
    }
    /// The project's `[prose]` configuration, present only when it enables checking.
    pub fn prose(&self) -> Option<&std::sync::Arc<crate::prose::Configuration>> {
        self.prose.as_ref()
    }
    pub fn checks(&self) -> &std::sync::Arc<crate::checks::Configuration> {
        &self.checks
    }
    /// Changes whenever a document is saved or the project is read again.
    pub const fn saved_revision(&self) -> SavedRevision {
        self.saves
    }
    pub fn open_with_control(path: &Path, control: &dyn WorkControl) -> Result<Self, FileError> {
        Self::open_requested_with_control(path, None, control)
    }

    pub fn open_requested_with_control(
        path: &Path,
        requested: Option<&Path>,
        control: &dyn WorkControl,
    ) -> Result<Self, FileError> {
        control.checkpoint()?;
        let report = recite_config::discover_project(path)?;
        control.checkpoint()?;
        if !report.is_complete() {
            return Err(FileError::Incomplete);
        }
        let paths: Vec<_> = report
            .documents()
            .iter()
            .map(|d| d.path().to_owned())
            .collect();
        let requested = requested.map(|path| report.manifest().project_root().join(path));
        let current = match requested {
            Some(path) if paths.contains(&path) => path,
            Some(_) => return Err(FileError::Selection),
            None => paths.first().ok_or(FileError::Empty)?.clone(),
        };
        let saved: std::sync::Arc<str> = read_regular(&current)?.into();
        let recovery = RecoveryStore::open(&current)?;
        let mut context = crate::load_context(&report)?;
        if let Some(document) = report
            .documents()
            .iter()
            .find(|document| document.path() == current)
        {
            crate::share_saved_source(&mut context, document.key(), &saved);
        }
        control.checkpoint()?;
        let search = std::sync::Arc::new(recite_writer_model::SearchIndex::build_with_control(
            &context.documents,
            control,
        )?);
        let root = report.manifest().project_root().to_owned();
        let names = report
            .documents()
            .iter()
            .map(|d| (d.path().to_owned(), d.key().as_str().to_owned()))
            .collect();
        let prose = crate::prose::Configuration::capture(&report);
        let checks = crate::checks::Configuration::capture(&report);
        let manifest = manifest::ManifestDraft::open(&root)?;
        let watch = crate::external::Watch::new(&root);
        control.checkpoint()?;
        Ok(Self {
            saving: false,
            manifest,
            watch,
            external: None,
            builds: Default::default(),
            rename_review: None,
            rename_undo: Vec::new(),
            rename_redo: Vec::new(),
            declarations: None,
            settings: None,
            configuration_change: None,
            retained: Default::default(),
            paths,
            current,
            saved,
            names,
            recovery,
            context: context.into(),
            search,
            root,
            prose,
            checks,
            saves: SavedRevision::default(),
        })
    }

    pub fn search_index(&self) -> std::sync::Arc<recite_writer_model::SearchIndex> {
        self.search.clone()
    }
    pub fn path_for_document(&self, name: &str) -> Option<PathBuf> {
        self.names
            .iter()
            .find(|(_, key)| key.as_str() == name)
            .map(|(path, _)| path.clone())
    }

    pub fn document_name(&self) -> Result<&str, FileError> {
        self.names
            .get(&self.current)
            .map(String::as_str)
            .ok_or(FileError::Selection)
    }

    pub fn dirty(&self, source: &str) -> bool {
        self.saved.as_ref() != source || self.recovery.pending()
    }

    pub fn has_recovery(&self) -> bool {
        self.recovery.snapshot().is_some() || self.manifest.dirty()
    }

    pub fn checkpoint(&mut self, workbench: &Workbench) -> Result<(), FileError> {
        self.require_project_edit_ready()?;
        self.recovery.persist(self.recovery_value(workbench))
    }
    fn recovery_value(&self, workbench: &Workbench) -> Option<Recovery> {
        (workbench.has_draft() || self.saved.as_ref() != workbench.document().source())
            .then(|| Recovery::new(self.saved.clone(), workbench.recovery()))
    }

    pub fn recovery_error(&self) -> Option<String> {
        self.recovery.error().or_else(|| {
            self.declarations
                .as_ref()
                .and_then(|s| s.source.as_ref())
                .and_then(|s| s.recovery_error())
        })
    }
    pub fn queue_checkpoint(&mut self, workbench: &Workbench) -> Result<(), FileError> {
        self.require_project_edit_ready()?;
        self.recovery.queue(self.recovery_value(workbench))
    }

    pub fn export(&self, workbench: &Workbench) -> Result<PathBuf, FileError> {
        crate::export_recovery(
            &self.current,
            &Recovery::new(self.saved.clone(), workbench.recovery()),
        )
    }
}

#[cfg(test)]
mod tests;
