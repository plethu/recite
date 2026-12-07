//! Starting, restarting or applying an edit first: one action that the preview head and, while it
//! lies over the head, the Configure preview slip both show, so it keeps one name and one state.
use super::*;
use recite_writer_model::PreviewPage;

/// The run's start action as a view shows it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TrialSubmission {
    /// The words on the control, which can leave "preview" to the sheet around it.
    pub face: &'static str,
    /// The words read aloud.
    pub name: &'static str,
    pub available: bool,
    /// The run's next step, so the action takes the primary plate.
    pub leads: bool,
    /// Pressing it applies the writer's unfinished edit before starting.
    pub applies_edit: bool,
}

/// Whether the run waits only for the writer to go on: no replies, question or effect pending.
fn can_continue(page: &PreviewPage) -> bool {
    page.choices.is_empty()
        && !page.ended
        && page.condition.is_none()
        && page.waiting_effect.is_none()
}

impl Writer {
    fn trial_page(&self) -> Option<&PreviewPage> {
        self.session
            .model()
            .preview_page()
            .filter(|_| self.trial.visible)
    }

    /// The run can go on now: Continue is available and leads.
    pub fn trial_continues(&self) -> bool {
        self.trial_page().is_some_and(can_continue)
            && self.unfinished_trial_edit().is_none()
            && !self.navigation.applying_preview()
            && !self.trial.busy()
    }

    pub fn trial_submission(&self) -> TrialSubmission {
        let unfinished = self.unfinished_trial_edit().is_some();
        let retained = self.session.model().preview_page().is_some();
        let (face, name) = if self.navigation.applying_preview() {
            ("Applying edit…", "Applying edit…")
        } else if unfinished {
            ("Apply edit and preview", "Apply edit and preview")
        } else {
            (
                self.trial.submission_face(retained),
                self.trial.submission_caption(retained),
            )
        };
        // Quiet unless it is the run's next step, so Continue and the replies lead.
        let waiting = self
            .trial_page()
            .is_some_and(|page| !page.ended && !can_continue(page));
        TrialSubmission {
            face,
            name,
            available: self.phase() == Phase::Writing
                && !self.session.read_only()
                && !self.trial.busy()
                && !self.navigation.busy()
                && !self.work.busy()
                && !self.localisation.preview_blocked()
                && self.reading.script().is_ok_and(|script| !script.is_empty()),
            leads: (!self.trial_continues() && !waiting) || unfinished,
            applies_edit: unfinished,
        }
    }

    /// Start the run, or apply the unfinished edit first when there is one.
    pub fn submit_trial(&mut self) {
        if self.unfinished_trial_edit().is_some() {
            self.apply_trial_edit();
        } else {
            self.start_trial();
        }
    }
}
