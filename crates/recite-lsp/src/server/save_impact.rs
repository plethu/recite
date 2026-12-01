//! Dispatch of the save-impact worker. Saves arriving while it runs are
//! coalesced into its next run, and its findings join the workspace as an
//! ordinary update so they are published with each file's other diagnostics.

use super::{Server, ServerError, updates::Update};
use crate::save_impact::{ImpactBatch, Trigger};
use std::{path::PathBuf, sync::Arc};

#[derive(Default)]
pub(super) struct SaveImpactState {
    pub(super) queue: Vec<(PathBuf, Trigger)>,
    running: bool,
    /// Warnings already logged, so a broken baseline is reported once rather
    /// than on every save.
    warnings: Vec<String>,
}

impl Server {
    pub(super) fn schedule_save_impact(&mut self) -> Result<(), ServerError> {
        if self.save_impact.running || self.save_impact.queue.is_empty() {
            return Ok(());
        }
        let paths = std::mem::take(&mut self.save_impact.queue);
        self.workers
            .save_impact
            .try_send(paths)
            .map_err(|_| ServerError::WorkerPanic)?;
        self.save_impact.running = true;
        Ok(())
    }

    pub(super) fn save_impact_finished(&mut self, batch: ImpactBatch) -> Result<(), ServerError> {
        self.save_impact.running = false;
        if self.shutdown_requested {
            return Ok(());
        }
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
