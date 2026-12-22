//! A finished run saved as a fixture, so a path found by playing is played again by every check.
use super::*;
use crate::workspaces::tools;
use recite_core::DocumentKey;
use recite_writer_model::RecordedRun;
use recite_writer_session::fixtures::{self, Proposal, Saved};
use std::path::PathBuf;

pub struct RunFixture {
    document: DocumentKey,
    pub stage: Stage,
}

pub enum Stage {
    Proposing,
    Naming(Naming),
    Saved(Saved),
    Refused(String),
}

pub struct Naming {
    pub proposal: Arc<Proposal>,
    pub name: String,
    pub refusal: Option<String>,
    saving: bool,
}

pub enum Work {
    Propose {
        root: PathBuf,
        run: RecordedRun,
    },
    Save {
        proposal: Arc<Proposal>,
        name: String,
    },
}

pub enum Completed {
    Proposed(Result<Arc<Proposal>, String>),
    Saved(Result<Saved, String>),
}

impl Work {
    pub(crate) fn not_started(self, error: String) -> Completed {
        match self {
            Self::Propose { .. } => Completed::Proposed(Err(error)),
            Self::Save { .. } => Completed::Saved(Err(error)),
        }
    }

    pub(crate) fn execute(self) -> Completed {
        match self {
            Self::Propose { root, run } => {
                Completed::Proposed(fixtures::propose(&root, run).map(Arc::new))
            }
            Self::Save { proposal, name } => Completed::Saved(proposal.save(&name)),
        }
    }
}

impl Writer {
    pub fn offers_run_fixture(&self) -> bool {
        self.session.project().is_some()
            && self.trial.visible
            && self
                .session
                .model()
                .preview_page()
                .is_some_and(|page| page.ended)
    }

    /// The saving of the run on show; none for a run of another document.
    pub fn run_fixture(&self) -> Option<&Stage> {
        self.trial
            .fixture
            .as_ref()
            .filter(|fixture| fixture.document == *self.session.model().document().key())
            .map(|fixture| &fixture.stage)
    }

    /// The controls stay live through their own work, so none of them loses focus to it.
    pub fn run_fixture_blocked(&self) -> bool {
        self.project_action_blocked() && !self.run_fixture_pending()
    }

    fn run_fixture_pending(&self) -> bool {
        matches!(
            self.run_fixture(),
            Some(Stage::Proposing | Stage::Naming(Naming { saving: true, .. }))
        )
    }

    pub fn propose_run_fixture(&mut self) {
        if !self.offers_run_fixture() || self.project_action_blocked() {
            return;
        }
        let Some(root) = self.session.project_root().map(ToOwned::to_owned) else {
            return;
        };
        let Some(run) = self.session.model().recorded_run() else {
            return;
        };
        self.trial.fixture = Some(RunFixture {
            document: self.session.model().document().key().clone(),
            stage: Stage::Proposing,
        });
        self.submit_run_fixture(Work::Propose { root, run });
    }

    pub fn name_run_fixture(&mut self, name: String) {
        if let Some(naming) = self.naming_run_fixture() {
            naming.name = name;
            naming.refusal = None;
        }
    }

    pub fn save_run_fixture(&mut self) {
        if self.project_action_blocked() {
            return;
        }
        let Some(naming) = self.naming_run_fixture() else {
            return;
        };
        naming.saving = true;
        let work = Work::Save {
            proposal: Arc::clone(&naming.proposal),
            name: naming.name.clone(),
        };
        self.submit_run_fixture(work);
    }

    pub fn cancel_run_fixture(&mut self) {
        if !self.run_fixture_pending() {
            self.trial.fixture = None;
            self.focus_pane(PaneMotion::To(Pane::Preview));
        }
    }

    fn naming_run_fixture(&mut self) -> Option<&mut Naming> {
        self.run_fixture()?;
        match &mut self.trial.fixture.as_mut()?.stage {
            Stage::Naming(naming) => Some(naming),
            _ => None,
        }
    }

    fn submit_run_fixture(&mut self, work: Work) {
        self.submit_tool(tools::Work::Fixture(Box::new(work)));
    }

    pub(crate) fn accept_run_fixture(&mut self, completed: Completed) {
        self.status = match &completed {
            Completed::Saved(Ok(saved)) => format!("Saved the run as {}.", saved.key),
            Completed::Saved(Err(_)) => "The fixture was not saved.".into(),
            Completed::Proposed(_) => "Ready".into(),
        };
        // A new run started meanwhile has taken the place of the one this answers.
        let Some(fixture) = self.trial.fixture.as_mut() else {
            return;
        };
        match (completed, &mut fixture.stage) {
            (Completed::Proposed(Ok(proposal)), stage) => {
                *stage = Stage::Naming(Naming {
                    name: proposal.name.clone(),
                    proposal,
                    refusal: None,
                    saving: false,
                });
            }
            (Completed::Saved(Ok(saved)), stage) => *stage = Stage::Saved(saved),
            (Completed::Saved(Err(error)), Stage::Naming(naming)) => {
                naming.saving = false;
                naming.refusal = Some(error);
            }
            (Completed::Proposed(Err(error)) | Completed::Saved(Err(error)), stage) => {
                *stage = Stage::Refused(error);
            }
        }
        if self.offers_run_fixture() && self.run_fixture().is_some() {
            self.focus_pane(PaneMotion::To(Pane::Preview));
        }
    }
}

#[cfg(test)]
mod tests;
