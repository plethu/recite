//! `report`: what a change does to a project's dialogue, gathered for review.
//!
//! It builds the project at the given revision and as it is now, then compares the two builds:
//! lines and choices by stable ID, saves by `save impact`, reach by the project's fixtures, and
//! translation work by `catalog status`. Each build compiles the project once, and each fixture
//! runs once from the scene it names.

mod render;

use std::collections::BTreeSet;
use std::io::Write;
use std::path::PathBuf;

use recite_build::Baseline;
use recite_compiler::authoring::{BuildControl, DialogueChanges, reached};
use recite_config::ProjectDiscoveryReport;
use recite_core::compiled::CompiledDialogue;
use recite_core::project::ProjectScene;
use recite_runtime::resume::analyze_save_impact;

use crate::args::{COVERAGE_MAX_STEPS, ChangeReportFormat, ReportArgs};
use crate::assets::{self, DialogueBuild};
use crate::error::CliError;
use crate::fs::{fixture_scene, warn_unnamed_scene};
use crate::i18n::Messages;

use super::catalog;
use super::coverage::LoadedFixture;

pub(super) fn run(
    args: &ReportArgs,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
    messages: &Messages,
) -> Result<(), CliError> {
    let discovery = recite_config::discover_project(&args.project_root)
        .map_err(|source| CliError::ProjectDiscovery { source })?;
    let (baseline, candidate) = assets::baseline_beside(
        &args.project_root,
        &Baseline::Revision(args.since.clone()),
        || recite_build::build_dialogue(&discovery, &BuildControl::new()),
    );
    let baseline = baseline
        .map_err(|error| assets::reported(error, stderr, messages))?
        .map(DialogueBuild::into_dialogue);
    let candidate = candidate.map_err(|error| assets::reported(error, stderr, messages))?;
    let candidate = match (&baseline, candidate) {
        (Some(baseline), Some(candidate)) => Some(candidate.into_comparable(baseline)?),
        (_, candidate) => candidate.map(DialogueBuild::into_dialogue),
    };
    let fixtures = ProjectFixtures::read(&discovery);
    let (before, after) = (baseline.as_ref(), candidate.as_ref());
    let changed = match (before, after) {
        (Some(before), Some(after)) => !same_build(before, after),
        (before, after) => before.is_some() || after.is_some(),
    };
    let report = if changed {
        let changes = DialogueChanges::between(before, after);
        let saves = match (before, after) {
            (Some(before), Some(after)) => Some(saves(before, after)?),
            _ => None,
        };
        let reach = match after {
            Some(after) if !fixtures.paths.is_empty() => {
                Some(reach(after, &changes, &fixtures, stderr, messages)?)
            }
            _ => None,
        };
        let translations = translations(&discovery, &changes, stderr, messages)?;
        ChangeReport::Changed(Box::new(Changed {
            changes,
            saves,
            reach,
            has_fixtures: !fixtures.paths.is_empty(),
            translations,
        }))
    } else {
        ChangeReport::Unchanged
    };
    match args.format {
        ChangeReportFormat::Text => render::write_text(stdout, messages, &args.since, &report),
        ChangeReportFormat::Markdown => {
            render::write_markdown(stdout, messages, &args.since, &report)
        }
        ChangeReportFormat::Json => render::write_json(stdout, &args.since, &report),
    }
}

/// What a change does to a project's dialogue.
enum ChangeReport {
    Unchanged,
    Changed(Box<Changed>),
}

struct Changed {
    changes: DialogueChanges,
    /// None when one side builds no scene, so no save can be carried across.
    saves: Option<Saves>,
    /// None when the project has no fixtures or no longer builds a scene.
    reach: Option<Reach>,
    has_fixtures: bool,
    /// Only the catalogues this change gives work to.
    translations: Vec<CatalogWork>,
}

struct Saves {
    total: usize,
    resumed: usize,
    /// Blocks holding a save point that falls back, each once, in baseline order.
    fallback_blocks: Vec<String>,
}

/// What the project's fixtures reach of the new and revised content.
struct Reach {
    /// Added or revised lines and choices that no fixture visits or chooses.
    unreached: Vec<String>,
    arms_taken: usize,
    arms_total: usize,
}

struct CatalogWork {
    catalog: String,
    entries: usize,
}

/// The project's scenes and the fixtures `[discovery].fixtures` selects, to run on the candidate.
struct ProjectFixtures {
    scenes: Vec<ProjectScene>,
    paths: Vec<PathBuf>,
}

impl ProjectFixtures {
    fn read(discovery: &ProjectDiscoveryReport) -> Self {
        let manifest = discovery.manifest();
        let (fixtures, _) = manifest.discover_fixtures();
        Self {
            scenes: manifest.source().manifest().scenes.clone(),
            paths: fixtures
                .iter()
                .map(|fixture| fixture.path().to_owned())
                .collect(),
        }
    }

    /// Every scene's start block, each once.
    fn blocks(&self) -> BTreeSet<&str> {
        self.scenes
            .iter()
            .map(|scene| scene.block.as_str())
            .collect()
    }
}

fn same_build(before: &CompiledDialogue, after: &CompiledDialogue) -> bool {
    matches!(
        (before.content_fingerprint(), after.content_fingerprint()),
        (Ok(before), Ok(after)) if before == after
    )
}

fn saves(before: &CompiledDialogue, after: &CompiledDialogue) -> Result<Saves, CliError> {
    let report = analyze_save_impact(before, after)?;
    let summary = report.summary();
    let mut seen = BTreeSet::new();
    let fallback_blocks = report
        .fallbacks()
        .map(|point| point.block_id.as_str())
        .filter(|block| seen.insert(*block))
        .map(str::to_owned)
        .collect();
    Ok(Saves {
        total: summary.total,
        resumed: summary.total - summary.fallback,
        fallback_blocks,
    })
}

/// Runs every fixture from every scene's start block; a unit counts as reached when any run
/// reaches it.
fn reach(
    dialogue: &CompiledDialogue,
    changes: &DialogueChanges,
    fixtures: &ProjectFixtures,
    stderr: &mut dyn Write,
    messages: &Messages,
) -> Result<Reach, CliError> {
    let mut runs = Vec::new();
    for path in &fixtures.paths {
        let fixture = LoadedFixture::load(path)?;
        let blocks = match fixture_scene(&fixtures.scenes, path, fixture.fixture())? {
            Some(scene) => BTreeSet::from([scene.block.as_str()]),
            None => {
                warn_unnamed_scene(&fixtures.scenes, path, stderr, messages)?;
                fixtures.blocks()
            }
        };
        for block in blocks {
            runs.push(fixture.observe(dialogue, block, COVERAGE_MAX_STEPS)?);
        }
    }
    let reached = reached(dialogue, &runs);
    let lines = changes
        .lines
        .added_or_revised()
        .filter(|id| !reached.delivered(id))
        .map(|id| id.as_str().to_owned());
    let choices = changes
        .choices
        .added_or_revised()
        .filter(|id| !reached.selected(id))
        .map(|id| id.as_str().to_owned());
    let arms = reached.arms();
    Ok(Reach {
        unreached: lines.chain(choices).collect(),
        arms_taken: arms.visited,
        arms_total: arms.total,
    })
}

/// Per catalogue, the entries for added or revised lines and choices that a translator has to
/// translate or review, whether or not the change refreshed the catalogue.
fn translations(
    discovery: &ProjectDiscoveryReport,
    changes: &DialogueChanges,
    stderr: &mut dyn Write,
    messages: &Messages,
) -> Result<Vec<CatalogWork>, CliError> {
    let changed = changes
        .lines
        .added_or_revised()
        .map(|id| id.as_str())
        .chain(changes.choices.added_or_revised().map(|id| id.as_str()))
        .collect::<BTreeSet<_>>();
    if changed.is_empty() || discovery.catalogs().is_empty() {
        return Ok(Vec::new());
    }
    Ok(catalog::statuses(discovery, stderr, messages)?
        .into_iter()
        .map(|(catalog, status)| CatalogWork {
            catalog,
            entries: status
                .items
                .iter()
                .filter(|item| changed.contains(catalog::base_context(&item.context)))
                .count(),
        })
        .filter(|work| work.entries > 0)
        .collect())
}
