//! Dialogue coverage from deterministic fixture runs.
//!
//! Coverage is relative to the fixtures that ran. An unobserved item is one no run reached;
//! [`DialoguePaths`] says whether any could. Callers drive the runtime with each fixture and hand
//! over what the run observed; this module owns the units, their states and the report identity
//! that tells a reader when a saved report no longer describes the current inputs.

mod inventory;
mod paths;
mod reached;
mod reply;
mod report;

use std::fmt;

use recite_core::compiled::{
    BlockIndex, BranchArm, ContentFingerprint, SchemaFingerprint, StatementIndex,
};
use recite_core::{BlockId, ChoiceId, LineId, SourceSpan};

pub use paths::{
    CoverageScope, DialoguePaths, PlayAnswer, PlayLeg, SceneFinding, ScenePaths, ScenePlay,
};
pub use reached::{Reached, reached};
pub use reply::{PromptSite, ReplyFailure, quoted};
pub use report::{CoverageError, CoverageReport, coverage_report};

pub const COVERAGE_REPORT_VERSION: &str = "coverage/1";

/// Something a fixture run can reach.
#[derive(Clone, Debug, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub enum CoverageUnit {
    Block(BlockId),
    Line(LineId),
    Choice(ChoiceId),
    Arm(ArmKey),
}

impl CoverageUnit {
    #[must_use]
    pub fn kind(&self) -> CoverageKind {
        match self {
            Self::Block(_) => CoverageKind::Block,
            Self::Line(_) => CoverageKind::Line,
            Self::Choice(_) => CoverageKind::Choice,
            Self::Arm(_) => CoverageKind::Arm,
        }
    }

    #[must_use]
    pub fn key(&self) -> &str {
        match self {
            Self::Block(id) => id.as_str(),
            Self::Line(id) => id.as_str(),
            Self::Choice(id) => id.as_str(),
            Self::Arm(key) => key.as_str(),
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub enum CoverageKind {
    Block,
    Line,
    Choice,
    Arm,
}

/// An `:if` or `:match` arm, named `<file>:<line>:<column>#<arm>` after its branching statement.
///
/// Arms have no author-visible ID, so unlike line and choice IDs this key moves when the source
/// above the statement is edited.
#[derive(Clone, Debug, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub struct ArmKey(String);

impl ArmKey {
    fn new(statement: &SourceSpan, arm: &str) -> Self {
        Self(format!(
            "{}:{}:{}#{arm}",
            statement.file,
            statement.start.line(),
            statement.start.column()
        ))
    }

    /// Parses a key as written in a requirement list; it matches only an arm with that exact key.
    #[must_use]
    pub fn parse(key: &str) -> Self {
        Self(key.to_owned())
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for ArmKey {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

/// What the fixtures did with one item.
///
/// Exhaustive on purpose, as are [`UnmetReason`] and [`RunFailure`]: a report renders each case, so
/// adding one is a breaking change.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub enum CoverageState {
    /// Entered, delivered, selected or taken by at least one run.
    Visited,
    /// A choice some run offered but none selected.
    OfferedOnly,
    Unobserved,
}

#[derive(Clone, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub struct CoverageItem {
    pub unit: CoverageUnit,
    pub block: BlockId,
    pub location: SourceSpan,
    pub state: CoverageState,
    /// Runs, by index, that visited the item, or that offered it when it is offered-only.
    pub observed_by: Vec<usize>,
}

/// The inputs a report describes. A report whose identity differs from the current one is stale.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CoverageIdentity {
    pub asset_id: String,
    pub asset_fingerprint: ContentFingerprint,
    pub schema_fingerprint: SchemaFingerprint,
    pub entry_block: BlockId,
    pub fixtures: Vec<FixtureIdentity>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FixtureIdentity {
    pub path: String,
    pub fingerprint: ContentFingerprint,
    pub locale: Option<String>,
    pub catalogues: Vec<CatalogueIdentity>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CatalogueIdentity {
    pub path: String,
    pub fingerprint: ContentFingerprint,
}

/// What one fixture run reached. Order is not significant.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FixtureRun {
    pub fixture: FixtureIdentity,
    pub observations: Vec<Observation>,
    pub outcome: RunOutcome,
    /// Runtime operations performed: steps, condition results, choices and acknowledgements.
    pub steps: usize,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Observation {
    Line(LineId),
    Offered(ChoiceId),
    Selected(ChoiceId),
    /// A divert or choice entered a block; the run's entry block counts without one.
    EnteredBlock(BlockIndex),
    TookBranch {
        statement: StatementIndex,
        arm: BranchArm,
    },
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum RunOutcome {
    Completed,
    /// The run reached its operation budget, as a cycle the fixture never leaves does.
    StoppedAtLimit {
        limit: usize,
    },
    Failed(RunFailure),
}

impl RunOutcome {
    #[must_use]
    pub fn is_completed(&self) -> bool {
        matches!(self, Self::Completed)
    }

    /// Whether the scene ended, even with replies the fixture never used.
    #[must_use]
    pub fn reached_end(&self) -> bool {
        matches!(
            self,
            Self::Completed | Self::Failed(RunFailure::Reply(ReplyFailure::LeftOver { .. }))
        )
    }
}

/// Why a run stopped early. All but `Error` are values or choices the fixture did not supply; the run never
/// invents a default for them.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum RunFailure {
    MissingCondition {
        query: String,
    },
    /// The query was checked again after the last value the fixture listed for it.
    ConditionValuesUsedUp {
        query: String,
        listed: usize,
    },
    Reply(ReplyFailure),
    MissingChoice {
        prompt_keys: Vec<String>,
    },
    /// The prompt was reached again after the last choice the fixture listed for it.
    ChoicesUsedUp {
        key: String,
        listed: usize,
    },
    UnacknowledgedEffect {
        effect: String,
    },
    /// The runtime, or a fixture value it could not use, reported an error.
    Error {
        message: String,
    },
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
#[non_exhaustive]
pub struct CoverageCounts {
    pub total: usize,
    pub visited: usize,
    pub offered_only: usize,
}

/// A required unit that the fixtures did not visit.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct UnmetRequirement {
    pub unit: CoverageUnit,
    pub reason: UnmetReason,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum UnmetReason {
    /// No run visited it. `entered_block_by` lists the runs that reached its block, which are the
    /// fixtures to extend.
    NotVisited {
        state: CoverageState,
        entered_block_by: Vec<usize>,
    },
    /// The compiled dialogue has no such unit.
    NotInDialogue,
}
