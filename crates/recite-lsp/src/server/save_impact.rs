//! Dispatch of the save-impact worker. Saves arriving while it runs are
//! coalesced into its next run, and its findings join the workspace as an
//! ordinary update so they are published with each file's other diagnostics.
//!
//! A run slows keystroke analysis on large projects, so an edit interrupts it
//! and no run starts until editing has paused for [`QUIET`].

use super::{Server, ServerError};
use crate::protocol::Update;
use recite_build::save_impact::{ImpactBatch, Interrupted, Trigger};
use recite_compiler::authoring::BuildControl;
use std::{
    path::PathBuf,
    sync::Arc,
    time::{Duration, Instant},
};

/// How long editing must pause before a run starts.
const QUIET: Duration = Duration::from_millis(500);

#[derive(Default)]
pub(super) struct SaveImpactState {
    pub(super) queue: Vec<(PathBuf, Trigger)>,
    running: Option<Run>,
    last_edit: Option<Instant>,
    /// Warnings already logged, so a broken baseline is reported once rather
    /// than on every save.
    warnings: Vec<String>,
}

struct Run {
    paths: Vec<(PathBuf, Trigger)>,
    control: BuildControl,
}

impl SaveImpactState {
    /// Interrupts the running analysis, which starts again once editing pauses.
    pub(super) fn edited(&mut self) {
        self.last_edit = Some(now());
        self.interrupt();
    }

    /// When a queued run may start, if it is waiting for editing to pause.
    pub(super) fn waiting_until(&self) -> Option<Instant> {
        if self.running.is_some() || self.queue.is_empty() {
            return None;
        }
        self.last_edit
            .map(|edit| edit + QUIET)
            .filter(|start| *start > now())
    }

    pub(super) fn interrupt(&self) {
        if let Some(run) = &self.running {
            run.control.cancel();
        }
    }
}

impl Server {
    pub(super) fn schedule_save_impact(&mut self) -> Result<(), ServerError> {
        let state = &mut self.save_impact;
        if state.running.is_some() || state.queue.is_empty() || state.waiting_until().is_some() {
            return Ok(());
        }
        let run = Run {
            paths: std::mem::take(&mut state.queue),
            control: BuildControl::new(),
        };
        self.workers
            .save_impact
            .try_send((run.paths.clone(), run.control.clone()))
            .map_err(|_| ServerError::WorkerPanic)?;
        state.running = Some(run);
        Ok(())
    }

    pub(super) fn save_impact_finished(
        &mut self,
        result: Result<ImpactBatch, Interrupted>,
    ) -> Result<(), ServerError> {
        let run = self.save_impact.running.take();
        if self.shutdown_requested {
            return Ok(());
        }
        let batch = match result {
            Ok(batch) => batch,
            Err(Interrupted) => {
                if let Some(mut run) = run {
                    run.paths.append(&mut self.save_impact.queue);
                    self.save_impact.queue = run.paths;
                }
                return Ok(());
            }
        };
        for warning in &batch.warnings {
            if !self.save_impact.warnings.contains(warning) {
                self.log_warning(warning.clone())?;
            }
        }
        self.save_impact.warnings.clone_from(&batch.warnings);
        if batch.projects.is_empty() {
            return Ok(());
        }
        self.enqueue_update(Update::SaveImpact(Arc::new(batch)))
    }
}

#[allow(
    clippy::disallowed_methods,
    reason = "the pause before a run is editor pacing, not analysis input"
)]
fn now() -> Instant {
    Instant::now()
}
