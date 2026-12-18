use super::{
    Publication, Server, ServerError,
    requests::RequestState,
    workers::{AnalysisJob, AnalysisResult, QueryJob, QueryResult},
};
use crate::protocol::{remember_uri, response};
use lsp_server::{Notification, Request};
use lsp_types::notification::{Notification as _, PublishDiagnostics};
use recite_compiler::authoring::CancellationToken;
use std::sync::Arc;

impl Server {
    pub(super) fn prune_publications(&mut self) {
        self.output.retain(|publication| {
            let current = publication
                .fence
                .as_ref()
                .is_none_or(|fence| self.epochs.matches(fence));
            if !current
                && let lsp_server::Message::Notification(notification) = &publication.message
                && notification.method == PublishDiagnostics::METHOD
                && let Some(uri) = notification
                    .params
                    .get("uri")
                    .and_then(serde_json::Value::as_str)
                    .and_then(|uri| uri.parse::<lsp_types::Uri>().ok())
            {
                remember_uri(&mut self.dirty_diagnostics, uri);
            }
            current
        });
    }

    pub(super) fn known_scope(&self, uri: &lsp_types::Uri) -> Option<&str> {
        self.epochs
            .same_topology(&self.analyzed_epochs)
            .then(|| self.scopes.get(uri.as_str()))
            .flatten()
            .map(String::as_str)
    }
    pub(super) fn exclusive_update_partition(&self) -> Option<String> {
        if !self.epochs.same_topology(&self.analyzed_epochs) {
            return None;
        }
        let first = self.updates.front()?.1.changed_uri()?;
        let partition = self.scopes.get(first.as_str())?;
        self.updates
            .iter()
            .all(|(_, update)| {
                update
                    .changed_uri()
                    .and_then(|uri| self.scopes.get(uri.as_str()))
                    == Some(partition)
            })
            .then(|| partition.clone())
    }
    pub(super) fn schedule(&mut self) -> Result<(), ServerError> {
        if self.shutdown_requested {
            return Ok(());
        }
        self.schedule_save_impact()?;
        if self.analyzing.is_none()
            && !self
                .output
                .iter()
                .any(|publication| publication.fence.is_some())
            && (self.analyzed_revision != Some(self.revision) || !self.dirty_diagnostics.is_empty())
        {
            self.analysis_partition = self.exclusive_update_partition();
            let control = CancellationToken::new();
            tracing::trace!(
                phase = "analysis_dispatch",
                revision = self.revision.as_u64()
            );
            self.workers
                .analysis
                .try_send(AnalysisJob {
                    through: self.revision,
                    epochs: self.epochs.clone(),
                    updates: self
                        .updates
                        .iter()
                        .map(|(_, update)| Arc::clone(update))
                        .collect(),
                    refresh_uris: self.dirty_diagnostics.clone(),
                    control: control.clone(),
                })
                .map_err(|_| ServerError::WorkerPanic)?;
            self.analyzing = Some(control);
        }
        if self.querying.is_none()
            && let Some(workspace) = &self.workspace
        {
            let next = self
                .requests
                .values_mut()
                .filter(|pending| {
                    matches!(pending.state, RequestState::Queued(_))
                        && self.analyzed_epochs.matches(&pending.fence)
                })
                .min_by_key(|pending| pending.serial);
            if let Some(pending) = next
                && let Some(query) = pending.dispatch()
            {
                tracing::trace!(phase = "query_dispatch", serial = pending.serial.as_u64());
                self.workers
                    .query
                    .try_send(QueryJob {
                        serial: pending.serial,
                        query,
                        workspace: Arc::clone(workspace),
                        control: pending.control.clone(),
                    })
                    .map_err(|_| ServerError::WorkerPanic)?;
                self.querying = Some((pending.serial, pending.control.clone()));
            }
        }
        Ok(())
    }
    pub(super) fn analysis_finished(&mut self, result: AnalysisResult) -> Result<(), ServerError> {
        tracing::trace!(
            phase = "analysis_observed",
            revision = result.through.as_u64()
        );
        self.analyzing = None;
        self.analysis_partition = None;
        let Some(snapshot) = result.result.map_err(ServerError::Authoring)? else {
            return Ok(());
        };
        // A fully finished worker candidate may be retained even if a newer edit
        // arrived meanwhile. Publication and each query still have their own fence.
        self.updates
            .retain(|(revision, _)| *revision > result.through);
        self.analyzed_revision = Some(result.through);
        self.analyzed_epochs = result.epochs.clone();
        self.workspace = Some(snapshot.workspace);
        self.scopes = snapshot.scopes;
        if !self.shutdown_requested {
            for params in snapshot.diagnostics {
                let fence = result
                    .epochs
                    .fence(self.scopes.get(params.uri.as_str()).map(String::as_str));
                if self.epochs.matches(&fence) {
                    self.dirty_diagnostics.retain(|uri| uri != &params.uri);
                    self.enqueue(Publication {
                        message: Notification::new(PublishDiagnostics::METHOD.to_owned(), params)
                            .into(),
                        fence: Some(fence),
                    })?;
                } else {
                    remember_uri(&mut self.dirty_diagnostics, params.uri);
                }
            }
            // Hints and colours in one document depend on the others and on the schema.
            let fence = result.epochs.fence(None);
            if self.epochs.matches(&fence) {
                for method in self.refresh.methods() {
                    let id = format!("{method}#{}", result.through.as_u64());
                    let request =
                        Request::new(id.into(), method.to_owned(), serde_json::Value::Null);
                    self.enqueue(Publication {
                        message: request.into(),
                        fence: Some(fence.clone()),
                    })?;
                }
            }
        }
        Ok(())
    }
    pub(super) fn query_finished(&mut self, result: QueryResult) {
        tracing::trace!(phase = "query_observed", serial = result.serial.as_u64());
        if self
            .querying
            .as_ref()
            .is_some_and(|(serial, _)| *serial == result.serial)
        {
            self.querying = None;
        }
        let Some((id, pending)) = self
            .requests
            .iter_mut()
            .find(|(_, pending)| pending.serial == result.serial)
        else {
            return;
        };
        if matches!(pending.state, RequestState::Running) {
            pending.state = RequestState::Ready(response(id.clone(), result.result));
        }
    }
}
