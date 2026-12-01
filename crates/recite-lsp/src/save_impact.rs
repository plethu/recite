//! Where saves from a project's `[saves] baseline` fall back after its saved
//! sources change.
//!
//! This needs a full project build, which is too slow for keystrokes, so it
//! runs on its own worker after a save and its findings join the workspace as
//! an update. The classification is the runtime's [`analyze_save_impact`];
//! this module only places it on block headers and the manifest.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use recite_build::{AssetError, Baseline, CompiledAssets};
use recite_config::{PROJECT_MANIFEST_FILE, discover_project};
use recite_core::Diagnostic;
use recite_core::project::ProjectManifest;
use recite_runtime::resume::analyze_save_impact;

mod placement;
use placement::Groups;

/// Why a project is analyzed.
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

impl ProjectImpact {
    fn is_empty(&self) -> bool {
        self.sources.is_empty() && self.manifest.is_none()
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct ManifestImpact {
    pub(crate) path: PathBuf,
    pub(crate) text: Arc<str>,
    pub(crate) diagnostics: Vec<Diagnostic>,
}

/// One worker run: refreshed projects, and why any could not be analyzed.
#[derive(Debug, Default)]
pub(crate) struct ImpactBatch {
    pub(crate) projects: Vec<ProjectImpact>,
    pub(crate) warnings: Vec<String>,
}

/// Analyzes projects, keeping each baseline revision's build between runs.
#[derive(Default)]
pub(crate) struct ImpactAnalyzer {
    /// Builds by project root and commit, so a moved branch is rebuilt.
    revisions: BTreeMap<(PathBuf, String), Arc<CompiledAssets>>,
    /// The last findings of each analyzed project, so unchanged findings are
    /// not published again.
    analyzed: BTreeMap<PathBuf, ProjectImpact>,
}

impl ImpactAnalyzer {
    pub(crate) fn run(&mut self, paths: &[(PathBuf, Trigger)]) -> ImpactBatch {
        let mut roots = BTreeMap::new();
        for (path, trigger) in paths {
            if let Some(root) = manifest_directory(path) {
                let saved = roots.entry(root).or_insert(false);
                *saved |= *trigger == Trigger::Saved;
            }
        }
        let mut batch = ImpactBatch::default();
        for (root, saved) in roots {
            if !saved && self.analyzed.contains_key(&root) {
                continue;
            }
            let mut impact = ProjectImpact {
                root: root.clone(),
                ..ProjectImpact::default()
            };
            if let Err(warning) = self.analyze(&root, &mut impact) {
                batch.warnings.push(warning);
            }
            let changed = match self.analyzed.insert(root, impact.clone()) {
                Some(previous) => previous != impact,
                None => !impact.is_empty(),
            };
            if changed {
                batch.projects.push(impact);
            }
        }
        batch
    }

    fn analyze(&mut self, root: &Path, impact: &mut ProjectImpact) -> Result<(), String> {
        let manifest_path = root.join(PROJECT_MANIFEST_FILE);
        let Ok(text) = std::fs::read_to_string(&manifest_path) else {
            return Ok(());
        };
        // Most projects configure no baseline; read only the manifest for them.
        let Some(manifest) = ProjectManifest::load_str(PROJECT_MANIFEST_FILE, &text).manifest
        else {
            return Ok(());
        };
        let Some(spec) = manifest.saves.baseline.as_deref() else {
            return Ok(());
        };
        let baseline = Baseline::parse(spec, root);
        let baselines = self
            .baseline(root, &baseline)
            .map_err(|error| format!("save impact against `{spec}`: {error}"))?;
        let discovery = discover_project(root).map_err(|error| error.to_string())?;
        // Content with errors has no build to compare; the editor already
        // shows those errors.
        let candidates = match recite_build::build_discovered(discovery) {
            Ok(candidates) => candidates,
            Err(AssetError::Rejected(_)) => return Ok(()),
            Err(error) => return Err(format!("save impact: {error}")),
        };
        let mut groups = Groups::default();
        for (asset, baseline) in baselines.iter() {
            let Some((_, candidate)) = candidates.iter().find(|(id, _)| id == asset) else {
                return Err(format!(
                    "save impact: the project no longer builds `{asset}`, which `{spec}` has"
                ));
            };
            let report = analyze_save_impact(baseline, candidate)
                .map_err(|error| format!("save impact for `{asset}`: {error}"))?;
            for point in report.fallbacks() {
                groups.add(asset, point);
            }
        }
        groups.place(root, &manifest_path, &text, &manifest, impact);
        Ok(())
    }

    fn baseline(
        &mut self,
        root: &Path,
        baseline: &Baseline,
    ) -> Result<Arc<CompiledAssets>, AssetError> {
        let Baseline::Revision(reference) = baseline else {
            return recite_build::load_baseline(root, baseline).map(Arc::new);
        };
        let commit = recite_build::git::commit_id(root, reference).map_err(|detail| {
            AssetError::Revision {
                reference: reference.clone(),
                detail,
            }
        })?;
        let key = (root.to_owned(), commit);
        if let Some(assets) = self.revisions.get(&key) {
            return Ok(Arc::clone(assets));
        }
        let assets = Arc::new(recite_build::load_baseline(root, baseline)?);
        // Keep only the current commit of each project.
        self.revisions.retain(|(cached, _), _| cached != root);
        self.revisions.insert(key, Arc::clone(&assets));
        Ok(assets)
    }
}

/// The directory of the nearest manifest at or above `path`.
fn manifest_directory(path: &Path) -> Option<PathBuf> {
    let start = std::fs::canonicalize(path).ok()?;
    start
        .ancestors()
        .find(|directory| directory.join(PROJECT_MANIFEST_FILE).is_file())
        .map(Path::to_owned)
}
