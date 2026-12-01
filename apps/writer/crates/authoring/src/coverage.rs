//! Which dialogue the project's fixtures reach, run against the project as it is written now.
//!
//! The project is compiled in memory from the captured revision, so a list stays honest about
//! unsaved edits, and [`FixtureCoverage::revision`] says which revision it describes.
use std::path::PathBuf;

use recite_compiler::authoring::{CoverageError, CoverageReport, FixtureRun, coverage_report};
use recite_core::BlockId;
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

pub struct CoverageRequest {
    source: PreviewRequest,
    block: String,
    fixtures: Vec<ProjectFixture>,
}

/// One coverage run: the report over the fixtures that loaded, and those that did not.
pub struct FixtureCoverage {
    pub revision: DocumentVersion,
    pub report: CoverageReport,
    pub unreadable: Vec<(ProjectFixture, FixtureLoadError)>,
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
    /// Captures the current revision for a coverage run that starts every fixture at `block`.
    pub fn coverage_request(
        &self,
        block: String,
        fixtures: Vec<ProjectFixture>,
    ) -> Result<CoverageRequest, WorkbenchError> {
        self.require_applied()?;
        Ok(CoverageRequest {
            source: PreviewRequest::capture(self.document(), None),
            block,
            fixtures,
        })
    }
}

impl CoverageRequest {
    pub fn revision(&self) -> DocumentVersion {
        self.source.revision()
    }

    /// Compiles the captured revision and runs each fixture from the block. Fixtures that cannot
    /// be read are set aside rather than failing the others.
    pub fn run(&self) -> Result<FixtureCoverage, CoverageFailure> {
        let (dialogue, _) = compile_snapshot(&self.source)?;
        let entry = BlockId::new(self.block.clone())
            .ok()
            .filter(|block| dialogue.blocks.iter().any(|candidate| &candidate.id == block))
            .ok_or_else(|| CoverageFailure::UnknownBlock(self.block.clone()))?;
        let mut runs = Vec::<FixtureRun>::new();
        let mut unreadable = Vec::new();
        for fixture in &self.fixtures {
            let (loaded, mut identity) = match load_identified_fixture(&fixture.path) {
                Ok(loaded) => loaded,
                Err(error) => {
                    unreadable.push((fixture.clone(), error));
                    continue;
                }
            };
            identity.path.clone_from(&fixture.key);
            // Lines, choices and arms do not depend on the locale, so a fixture's catalogues
            // are recorded in its identity but the run uses the source text.
            runs.push(observe_coverage(
                &dialogue, &self.block, &loaded, identity, None, STEP_LIMIT,
            )?);
        }
        Ok(FixtureCoverage {
            revision: self.revision(),
            report: coverage_report(&dialogue, &entry, &runs)?,
            unreadable,
        })
    }
}
