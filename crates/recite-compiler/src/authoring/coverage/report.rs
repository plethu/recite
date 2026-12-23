use std::collections::{BTreeMap, BTreeSet};

use recite_core::BlockId;
use recite_core::compiled::{
    BlockIndex, BranchArm, CompiledDialogue, StatementIndex,
    canonical_compiled_dialogue_fingerprint,
};

use super::inventory::{InventoryItem, Place, inventory};
use super::{
    CoverageCounts, CoverageIdentity, CoverageItem, CoverageKind, CoverageState, CoverageUnit,
    FixtureRun, Observation, RunOutcome, UnmetReason, UnmetRequirement,
};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CoverageReport {
    identity: CoverageIdentity,
    runs: Vec<(RunOutcome, usize)>,
    items: Vec<CoverageItem>,
    /// Per run, the blocks it entered, so an unmet requirement can name the fixtures to extend.
    entered: Vec<BTreeSet<BlockId>>,
}

#[derive(Clone, Debug, Eq, PartialEq, thiserror::Error)]
#[non_exhaustive]
pub enum CoverageError {
    #[error("entry block `{0}` is not in the compiled dialogue")]
    UnknownEntryBlock(BlockId),
    #[error("cannot fingerprint the compiled dialogue: {0}")]
    Fingerprint(String),
}

/// Aggregates fixture runs that all started at `entry_block` into one report.
pub fn coverage_report(
    dialogue: &CompiledDialogue,
    entry_block: &BlockId,
    runs: &[FixtureRun],
) -> Result<CoverageReport, CoverageError> {
    let entry = entry_index(dialogue, entry_block)?;
    report_on(dialogue, entry, runs, &inventory(dialogue))
}

pub(super) fn entry_index(
    dialogue: &CompiledDialogue,
    entry_block: &BlockId,
) -> Result<BlockIndex, CoverageError> {
    let lookup = dialogue.block_lookup.as_slice();
    lookup
        .binary_search_by(|entry| entry.id.as_str().cmp(entry_block.as_str()))
        .map(|found| lookup[found].index)
        .map_err(|_| CoverageError::UnknownEntryBlock(entry_block.clone()))
}

/// Aggregates runs from `entry` into a report on `items` alone.
pub(super) fn report_on<'i>(
    dialogue: &CompiledDialogue,
    entry: BlockIndex,
    runs: &[FixtureRun],
    items: impl IntoIterator<Item = &'i InventoryItem>,
) -> Result<CoverageReport, CoverageError> {
    let asset_fingerprint = canonical_compiled_dialogue_fingerprint(dialogue)
        .map_err(|error| CoverageError::Fingerprint(error.to_string()))?;
    let observed = runs
        .iter()
        .map(|run| RunObservations::new(entry, &run.observations))
        .collect::<Vec<_>>();
    let items = items
        .into_iter()
        .map(|item| {
            let runs_where = |test: &dyn Fn(&RunObservations) -> bool| {
                (0..observed.len())
                    .filter(|index| test(&observed[*index]))
                    .collect::<Vec<_>>()
            };
            let visited = runs_where(&|run| match &item.unit {
                CoverageUnit::Block(_) => run.entered.contains(&item.block),
                CoverageUnit::Line(id) => run.lines.contains(id.as_str()),
                CoverageUnit::Choice(id) => run.selected.contains(id.as_str()),
                CoverageUnit::Arm(_) => matches!(
                    item.place,
                    Place::Arm(statement, arm) if run.arms.contains(&(statement, arm))
                ),
            });
            let offered = match &item.unit {
                CoverageUnit::Choice(id) => runs_where(&|run| run.offered.contains(id.as_str())),
                _ => Vec::new(),
            };
            let (state, observed_by) = if !visited.is_empty() {
                (CoverageState::Visited, visited)
            } else if !offered.is_empty() {
                (CoverageState::OfferedOnly, offered)
            } else {
                (CoverageState::Unobserved, Vec::new())
            };
            CoverageItem {
                unit: item.unit.clone(),
                block: dialogue.blocks[item.block.as_u32() as usize].id.clone(),
                location: item.location.clone(),
                state,
                observed_by,
            }
        })
        .collect();

    let identity = CoverageIdentity {
        asset_id: dialogue.header.asset_id.as_str().to_owned(),
        asset_fingerprint,
        schema_fingerprint: dialogue.header.schema_fingerprint.clone(),
        entry_block: dialogue.blocks[entry.as_u32() as usize].id.clone(),
        fixtures: runs.iter().map(|run| run.fixture.clone()).collect(),
    };
    Ok(CoverageReport {
        identity,
        runs: runs
            .iter()
            .map(|run| (run.outcome.clone(), run.steps))
            .collect(),
        items,
        entered: observed
            .into_iter()
            .map(|run| {
                run.entered
                    .into_iter()
                    .filter_map(|block| {
                        Some(dialogue.blocks.get(block.as_u32() as usize)?.id.clone())
                    })
                    .collect()
            })
            .collect(),
    })
}

impl CoverageReport {
    #[must_use]
    pub fn identity(&self) -> &CoverageIdentity {
        &self.identity
    }

    /// Each run's outcome and operation count, in fixture order.
    pub fn runs(&self) -> impl ExactSizeIterator<Item = (&RunOutcome, usize)> {
        self.runs.iter().map(|(outcome, steps)| (outcome, *steps))
    }

    /// Every unit in block and statement order, blocks first.
    #[must_use]
    pub fn items(&self) -> &[CoverageItem] {
        &self.items
    }

    /// Whether every run completed. A stopped or failed run leaves the report partial, whatever
    /// the counts say.
    #[must_use]
    pub fn is_complete(&self) -> bool {
        self.runs.iter().all(|(outcome, _)| outcome.is_completed())
    }

    #[must_use]
    pub fn counts(&self, kind: CoverageKind) -> CoverageCounts {
        self.items
            .iter()
            .filter(|item| item.unit.kind() == kind)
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

    /// The required units no run visited, in requirement order. A required choice must be
    /// selected, not only offered.
    #[must_use]
    pub fn unmet(&self, required: &[CoverageUnit]) -> Vec<UnmetRequirement> {
        let items = self
            .items
            .iter()
            .map(|item| (&item.unit, item))
            .collect::<BTreeMap<_, _>>();
        required
            .iter()
            .filter_map(|unit| {
                let Some(item) = items.get(unit) else {
                    return Some(UnmetRequirement {
                        unit: unit.clone(),
                        reason: UnmetReason::NotInDialogue,
                    });
                };
                (item.state != CoverageState::Visited).then(|| UnmetRequirement {
                    unit: unit.clone(),
                    reason: UnmetReason::NotVisited {
                        state: item.state,
                        entered_block_by: (0..self.entered.len())
                            .filter(|run| self.entered[*run].contains(&item.block))
                            .collect(),
                    },
                })
            })
            .collect()
    }
}

struct RunObservations<'a> {
    entered: BTreeSet<BlockIndex>,
    lines: BTreeSet<&'a str>,
    offered: BTreeSet<&'a str>,
    selected: BTreeSet<&'a str>,
    arms: BTreeSet<(StatementIndex, BranchArm)>,
}

impl<'a> RunObservations<'a> {
    fn new(entry: BlockIndex, observations: &'a [Observation]) -> Self {
        let mut run = Self {
            entered: BTreeSet::from([entry]),
            lines: BTreeSet::new(),
            offered: BTreeSet::new(),
            selected: BTreeSet::new(),
            arms: BTreeSet::new(),
        };
        for observation in observations {
            match observation {
                Observation::Line(id) => {
                    run.lines.insert(id.as_str());
                }
                Observation::Offered(id) => {
                    run.offered.insert(id.as_str());
                }
                Observation::Selected(id) => {
                    run.selected.insert(id.as_str());
                }
                Observation::EnteredBlock(block) => {
                    run.entered.insert(*block);
                }
                Observation::TookBranch { statement, arm } => {
                    run.arms.insert((*statement, *arm));
                }
            }
        }
        run
    }
}
