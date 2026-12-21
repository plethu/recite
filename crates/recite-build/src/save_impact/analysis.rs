use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use recite_compiler::authoring::BuildControl;
use recite_config::{PROJECT_MANIFEST_FILE, discover_project};
use recite_core::project::ProjectManifest;
use recite_runtime::resume::analyze_save_impact_until;

use super::{ImpactBatch, ProjectImpact, Trigger};
use crate::{AssetError, Baseline, DialogueBuild};

mod placement;
use placement::Groups;

impl ProjectImpact {
    fn is_empty(&self) -> bool {
        self.sources.is_empty() && self.manifest.is_none()
    }
}

/// Analyzes projects, keeping each baseline revision's build between runs.
#[derive(Default)]
pub struct ImpactAnalyzer {
    /// Builds by project root and commit, so a moved branch is rebuilt. None when the project
    /// declared no scenes at that commit.
    revisions: BTreeMap<(PathBuf, String), Option<Arc<DialogueBuild>>>,
    /// The last findings of each analyzed project, so unchanged findings are
    /// not published again.
    analyzed: BTreeMap<PathBuf, ProjectImpact>,
}

/// The analysis was interrupted; nothing it found is kept.
#[derive(Debug, Eq, PartialEq)]
pub struct Interrupted;

impl ImpactAnalyzer {
    /// All findings of the project at `root` from its last complete run, changed or not.
    pub fn findings(&self, root: &Path) -> Option<&ProjectImpact> {
        self.analyzed.get(&manifest_directory(root)?)
    }

    pub fn run(
        &mut self,
        paths: &[(PathBuf, Trigger)],
        control: &BuildControl,
    ) -> Result<ImpactBatch, Interrupted> {
        let mut roots = BTreeMap::new();
        for (path, trigger) in paths {
            if let Some(root) = manifest_directory(path) {
                let saved = roots.entry(root).or_insert(false);
                *saved |= *trigger == Trigger::Saved;
            }
        }
        let mut batch = ImpactBatch::default();
        let mut analyzed = Vec::new();
        for (root, saved) in roots {
            if !saved && self.analyzed.contains_key(&root) {
                continue;
            }
            let mut impact = ProjectImpact {
                root: root.clone(),
                ..ProjectImpact::default()
            };
            match self.analyze(&root, &mut impact, control) {
                Ok(()) => {}
                Err(Failure::Interrupted) => return Err(Interrupted),
                Err(Failure::Warning(warning)) => batch.warnings.push(warning),
            }
            analyzed.push(impact);
        }
        // Commit only a complete run, so an interrupted one is repeated whole
        // and none of its findings are taken for already published.
        for impact in analyzed {
            let changed = match self.analyzed.insert(impact.root.clone(), impact.clone()) {
                Some(previous) => previous != impact,
                None => !impact.is_empty(),
            };
            if changed {
                batch.projects.push(impact);
            }
        }
        Ok(batch)
    }

    fn analyze(
        &mut self,
        root: &Path,
        impact: &mut ProjectImpact,
        control: &BuildControl,
    ) -> Result<(), Failure> {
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
        let baseline = self
            .baseline(root, &baseline, control)
            .map_err(|error| Failure::build(error, &format!("save impact against `{spec}`")))?;
        let discovery =
            discover_project(root).map_err(|error| Failure::Warning(error.to_string()))?;
        // Content with errors has no build to compare; the editor already
        // shows those errors.
        let candidate = match crate::build_dialogue(&discovery, control) {
            Ok(candidate) => candidate,
            Err(AssetError::Rejected(_)) => return Ok(()),
            Err(error) => return Err(Failure::build(error, "save impact")),
        };
        let no_longer_built = |asset: &str| {
            Failure::Warning(format!(
                "save impact: the project no longer builds `{asset}`, which `{spec}` has"
            ))
        };
        let (Some(baseline), Some(candidate)) = (baseline.as_deref(), candidate) else {
            return match baseline
                .as_deref()
                .and_then(|baseline| baseline.assets().first())
            {
                Some(asset) => Err(no_longer_built(asset)),
                None => Ok(()),
            };
        };
        if let Some(asset) = baseline.first_asset_missing_from(&candidate) {
            return Err(no_longer_built(asset));
        }
        let candidate = candidate
            .into_comparable(baseline.dialogue())
            .map_err(|error| Failure::build(error, "save impact"))?;
        let report = analyze_save_impact_until(baseline.dialogue(), &candidate, || {
            control.cancellation().is_some()
        })
        .map_err(|error| {
            Failure::Warning(format!(
                "save impact for `{}`: {error}",
                baseline.assets().join("`, `")
            ))
        })?
        .ok_or(Failure::Interrupted)?;
        let mut groups = Groups::default();
        for point in report.fallbacks() {
            groups.add(baseline.assets(), point);
        }
        groups.place(root, &manifest_path, &text, &manifest, impact);
        Ok(())
    }

    fn baseline(
        &mut self,
        root: &Path,
        baseline: &Baseline,
        control: &BuildControl,
    ) -> Result<Option<Arc<DialogueBuild>>, AssetError> {
        let Baseline::Revision(reference) = baseline else {
            return Ok(crate::load_baseline_dialogue(root, baseline, control)?.map(Arc::new));
        };
        let commit =
            crate::git::commit_id(root, reference).map_err(|detail| AssetError::Revision {
                reference: reference.clone(),
                detail,
            })?;
        let key = (root.to_owned(), commit);
        if let Some(build) = self.revisions.get(&key) {
            return Ok(build.clone());
        }
        let build = crate::load_baseline_dialogue(root, baseline, control)?.map(Arc::new);
        // Keep only the current commit of each project.
        self.revisions.retain(|(cached, _), _| cached != root);
        self.revisions.insert(key, build.clone());
        Ok(build)
    }
}

enum Failure {
    Interrupted,
    /// Why the project could not be analyzed, for the client's log.
    Warning(String),
}

impl Failure {
    fn build(error: AssetError, context: &str) -> Self {
        match error {
            AssetError::Cancelled => Self::Interrupted,
            error => Self::Warning(format!("{context}: {error}")),
        }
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
