//! What fixture runs reached together, whatever block each started from.

use std::collections::BTreeSet;

use recite_core::compiled::{BranchArm, CompiledDialogue, StatementIndex};
use recite_core::{ChoiceId, LineId};

use super::inventory::inventory;
use super::{CoverageCounts, FixtureRun, Observation};

/// The lines any run delivered, the choices any run selected, and how many branch arms the runs
/// took between them.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Reached {
    lines: BTreeSet<LineId>,
    choices: BTreeSet<ChoiceId>,
    arms: CoverageCounts,
}

/// Gathers `runs` in one pass over their observations and one over `dialogue`'s branch arms.
/// Unlike [`coverage_report`](super::coverage_report), the runs may start from different blocks and
/// no run is credited with what it reached.
#[must_use]
pub fn reached(dialogue: &CompiledDialogue, runs: &[FixtureRun]) -> Reached {
    let mut lines = BTreeSet::new();
    let mut choices = BTreeSet::new();
    let mut taken = BTreeSet::<(StatementIndex, BranchArm)>::new();
    for observation in runs.iter().flat_map(|run| &run.observations) {
        match observation {
            Observation::Line(id) => {
                lines.insert(id.clone());
            }
            Observation::Selected(id) => {
                choices.insert(id.clone());
            }
            Observation::TookBranch { statement, arm } => {
                taken.insert((*statement, *arm));
            }
            Observation::Offered(_) | Observation::EnteredBlock(_) => {}
        }
    }
    let arms = inventory(dialogue)
        .into_iter()
        .filter_map(|item| item.arm)
        .fold(CoverageCounts::default(), |mut counts, arm| {
            counts.total += 1;
            if taken.contains(&arm) {
                counts.visited += 1;
            }
            counts
        });
    Reached {
        lines,
        choices,
        arms,
    }
}

impl Reached {
    #[must_use]
    pub fn delivered(&self, line: &LineId) -> bool {
        self.lines.contains(line)
    }

    /// Whether a run selected the choice; being offered is not enough.
    #[must_use]
    pub fn selected(&self, choice: &ChoiceId) -> bool {
        self.choices.contains(choice)
    }

    /// Every branch arm in the dialogue, and how many a run took.
    #[must_use]
    pub fn arms(&self) -> CoverageCounts {
        self.arms
    }
}
