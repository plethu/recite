//! Which dialogue the project's fixtures reach, run against the project as it is written now.
//!
//! The project is compiled in memory from the captured revision, so a list stays honest about
//! unsaved edits, and [`FixtureCoverage::revision`] says which revision it describes.
use std::collections::BTreeSet;
use std::path::PathBuf;

use recite_compiler::authoring::{
    CoverageCounts, CoverageError, CoverageItem, CoverageKind, CoverageReport, CoverageState,
    CoverageUnit, FixtureRun, coverage_report,
};
use recite_core::BlockId;
use recite_core::compiled::{
    BlockIndex, CompiledDialogue, CompiledDivertTarget, CompiledStatementKind, StatementRange,
};
use recite_core::project::ProjectScene;
use recite_fixture::{FixtureError, FixtureLoadError, load_identified_fixture, observe_coverage};

use crate::preview::compile_snapshot;
use crate::workbench::{Workbench, WorkbenchError};
use crate::{DocumentVersion, PreviewError, PreviewRequest};

/// Stops a fixture that never reaches the end, as a loop it never leaves does.
const STEP_LIMIT: usize = 10_000;

/// A project fixture: its project-relative key, which names it in the report, and its path.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ProjectFixture {
    pub key: String,
    pub path: PathBuf,
}

/// The project as one revision captured it, ready to run fixtures off the interface thread.
pub struct CoverageRequest {
    source: PreviewRequest,
}

/// One coverage run: the report over the scene's fixtures, and those that could not run.
pub struct FixtureCoverage {
    pub revision: DocumentVersion,
    pub report: CoverageReport,
    /// Every item no run visited that the scene can reach, in source order.
    pub gaps: Vec<Gap>,
    pub not_run: Vec<(ProjectFixture, FixtureProblem)>,
    reachable: BTreeSet<BlockId>,
}

impl FixtureCoverage {
    /// How many items of `kind` the runs visited, out of those the scene can reach.
    pub fn counts(&self, kind: CoverageKind) -> CoverageCounts {
        self.report
            .items()
            .iter()
            .filter(|item| item.unit.kind() == kind && self.reachable.contains(&item.block))
            .fold(CoverageCounts::default(), |mut counts, item| {
                counts.total += 1;
                match item.state {
                    CoverageState::Visited => counts.visited += 1,
                    CoverageState::OfferedOnly => counts.offered_only += 1,
                    CoverageState::Unobserved => {}
                }
                counts
            })
    }
}

/// An item no run visited, with the words it says when it is a line or a reply.
pub struct Gap {
    pub item: CoverageItem,
    pub text: Option<String>,
    /// For a beat no run entered, the items inside it that it stands for.
    pub inside: Inside,
}

/// What an unentered beat holds, so its single row accounts for the summary's counts.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Inside {
    pub lines: usize,
    pub replies: usize,
    pub branches: usize,
}

#[derive(Debug, thiserror::Error)]
pub enum FixtureProblem {
    #[error(transparent)]
    Load(#[from] FixtureLoadError),
    #[error("recite.project.toml has no scene named {0}")]
    UnknownScene(String),
}

#[derive(Debug, thiserror::Error)]
pub enum CoverageFailure {
    #[error(transparent)]
    Compile(#[from] PreviewError),
    #[error("The project has no scene block named {0}.")]
    UnknownBlock(String),
    #[error(transparent)]
    Run(#[from] FixtureError),
    #[error(transparent)]
    Report(#[from] CoverageError),
}

impl Workbench {
    /// Captures the current revision for a coverage run.
    pub fn coverage_request(&self) -> Result<CoverageRequest, WorkbenchError> {
        self.require_applied()?;
        Ok(CoverageRequest {
            source: PreviewRequest::capture(self.document(), None),
        })
    }
}

impl CoverageRequest {
    pub fn revision(&self) -> DocumentVersion {
        self.source.revision()
    }

    /// Compiles the captured revision and runs the fixtures from `block`, leaving out those that
    /// name one of `scenes` starting elsewhere. Fixtures that cannot run are set aside rather than
    /// failing the others.
    pub fn run(
        &self,
        block: &str,
        scenes: &[ProjectScene],
        fixtures: &[ProjectFixture],
    ) -> Result<FixtureCoverage, CoverageFailure> {
        let (dialogue, _) = compile_snapshot(&self.source)?;
        let entry = BlockId::new(block)
            .ok()
            .filter(|id| dialogue.blocks.iter().any(|candidate| &candidate.id == id))
            .ok_or_else(|| CoverageFailure::UnknownBlock(block.to_owned()))?;
        let mut runs = Vec::<FixtureRun>::new();
        let mut not_run = Vec::new();
        for fixture in fixtures {
            let (loaded, mut identity) = match load_identified_fixture(&fixture.path) {
                Ok(loaded) => loaded,
                Err(error) => {
                    not_run.push((fixture.clone(), error.into()));
                    continue;
                }
            };
            if let Some(id) = loaded.scene() {
                match scenes.iter().find(|scene| scene.id == id) {
                    Some(scene) if scene.block == block => {}
                    Some(_) => continue,
                    None => {
                        let problem = FixtureProblem::UnknownScene(id.to_owned());
                        not_run.push((fixture.clone(), problem));
                        continue;
                    }
                }
            }
            identity.path.clone_from(&fixture.key);
            // Lines, choices and arms do not depend on the locale, so a fixture's catalogues
            // are recorded in its identity but the run uses the source text.
            runs.push(observe_coverage(
                &dialogue, block, &loaded, identity, None, STEP_LIMIT,
            )?);
        }
        let report = coverage_report(&dialogue, &entry, &runs)?;
        let reachable = reachable(&dialogue, &entry);
        Ok(FixtureCoverage {
            revision: self.revision(),
            gaps: gaps(&dialogue, &reachable, &report),
            report,
            not_run,
            reachable,
        })
    }
}

/// The items no run visited that the scene can reach, in source order. Beats only another scene
/// leads to are left out, and a beat no run entered stands for everything in it, so its lines,
/// replies and branches are not listed one by one.
fn gaps(
    dialogue: &CompiledDialogue,
    reachable: &BTreeSet<BlockId>,
    report: &CoverageReport,
) -> Vec<Gap> {
    let unentered = report
        .items()
        .iter()
        .filter_map(|item| match &item.unit {
            CoverageUnit::Block(id) if item.state != CoverageState::Visited => Some(id),
            _ => None,
        })
        .collect::<BTreeSet<_>>();
    let mut gaps = report
        .items()
        .iter()
        .filter(|item| item.state != CoverageState::Visited && reachable.contains(&item.block))
        .filter(|item| {
            matches!(item.unit, CoverageUnit::Block(_)) || !unentered.contains(&item.block)
        })
        .map(|item| Gap {
            text: match &item.unit {
                CoverageUnit::Line(id) => dialogue
                    .lines
                    .iter()
                    .find(|line| &line.id == id)
                    .map(|line| line.authored_source_text.clone()),
                CoverageUnit::Choice(id) => dialogue
                    .choices
                    .iter()
                    .find(|choice| &choice.id == id)
                    .map(|choice| choice.authored_source_text.clone()),
                CoverageUnit::Block(_) | CoverageUnit::Arm(_) => None,
            },
            inside: match &item.unit {
                CoverageUnit::Block(id) => inside(report, id),
                _ => Inside::default(),
            },
            item: item.clone(),
        })
        .collect::<Vec<_>>();
    gaps.sort_by(|a, b| position(a).cmp(&position(b)));
    gaps
}

fn position(gap: &Gap) -> (&str, u32, u32) {
    let location = &gap.item.location;
    (
        location.file.as_str(),
        location.start.line(),
        location.start.column(),
    )
}

/// The beats a run from `entry` could enter, following every divert and reply whatever the
/// conditions say.
fn reachable(dialogue: &CompiledDialogue, entry: &BlockId) -> BTreeSet<BlockId> {
    let mut found = BTreeSet::new();
    let mut pending = (0..)
        .map(BlockIndex::new)
        .zip(&dialogue.blocks)
        .find(|(_, block)| &block.id == entry)
        .map(|(index, _)| index)
        .into_iter()
        .collect::<Vec<_>>();
    while let Some(index) = pending.pop() {
        let block = &dialogue.blocks[index.as_u32() as usize];
        if !found.insert(block.id.clone()) {
            continue;
        }
        let mut ranges = vec![block.statements];
        while let Some(range) = ranges.pop() {
            let start = range.start.as_u32() as usize;
            for statement in &dialogue.statements[start..start + range.len as usize] {
                exits(dialogue, &statement.kind, &mut pending, &mut ranges);
            }
        }
    }
    found
}

/// Where a statement can lead: blocks it diverts to, and nested statements it can run.
fn exits(
    dialogue: &CompiledDialogue,
    statement: &CompiledStatementKind,
    blocks: &mut Vec<BlockIndex>,
    ranges: &mut Vec<StatementRange>,
) {
    let mut divert = |target: &CompiledDivertTarget| {
        if let CompiledDivertTarget::Block(target) = target {
            blocks.push(*target);
        }
    };
    match statement {
        CompiledStatementKind::Divert(target) => divert(target),
        CompiledStatementKind::Prompt { choices, .. } => {
            let first = choices.start.as_u32() as usize;
            dialogue.choices[first..first + choices.len as usize]
                .iter()
                .for_each(|choice| divert(&choice.target));
        }
        CompiledStatementKind::If {
            then_statements,
            else_statements,
            ..
        } => ranges.extend([*then_statements, *else_statements]),
        CompiledStatementKind::Match { arms, .. } => {
            let first = arms.start.as_u32() as usize;
            ranges.extend(
                dialogue.match_arms[first..first + arms.len as usize]
                    .iter()
                    .map(|arm| arm.statements),
            );
        }
        CompiledStatementKind::Line(_)
        | CompiledStatementKind::Effect(_)
        | CompiledStatementKind::End => {}
    }
}

fn inside(report: &CoverageReport, block: &BlockId) -> Inside {
    report
        .items()
        .iter()
        .filter(|item| &item.block == block)
        .fold(Inside::default(), |mut inside, item| {
            match item.unit.kind() {
                CoverageKind::Line => inside.lines += 1,
                CoverageKind::Choice => inside.replies += 1,
                CoverageKind::Arm => inside.branches += 1,
                CoverageKind::Block => {}
            }
            inside
        })
}
