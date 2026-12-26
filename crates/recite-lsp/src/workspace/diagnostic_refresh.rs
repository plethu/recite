use super::{DiagnosticRefresh, LspWorkspace, SchemaRefreshOutcome};
use crate::diagnostics::{DiagnosticPublishError, clear_diagnostics, publish_diagnostics};
use lsp_types::{PublishDiagnosticsParams, Uri};

impl DiagnosticRefresh {
    pub(crate) fn uri(&self) -> &Uri {
        match self {
            Self::Publish(diagnostics) => &diagnostics.uri,
            Self::Clear { uri, .. } => uri,
        }
    }

    pub(crate) fn into_uri(self) -> Uri {
        match self {
            Self::Publish(diagnostics) => diagnostics.uri,
            Self::Clear { uri, .. } => uri,
        }
    }
}

impl LspWorkspace {
    /// The notification that publishes `refresh`, in this workspace's catalog and encoding.
    pub(crate) fn publication(
        &self,
        refresh: DiagnosticRefresh,
    ) -> Result<PublishDiagnosticsParams, DiagnosticPublishError> {
        match refresh {
            DiagnosticRefresh::Publish(d) => publish_diagnostics(
                d.uri.clone(),
                &d.text,
                d.version,
                &d.diagnostics,
                &self.ui_catalog,
                &self.diagnostic_related_sources(&d.uri, &d.diagnostics),
                self.encoding,
            ),
            DiagnosticRefresh::Clear { uri, version, .. } => Ok(clear_diagnostics(uri, version)),
        }
    }

    /// The notification for `uri`'s diagnostics as they stand, or `None` when they belong to a
    /// snapshot that has since been replaced.
    pub(crate) fn current_publication(
        &self,
        uri: &Uri,
    ) -> Option<Result<PublishDiagnosticsParams, DiagnosticPublishError>> {
        let refresh = self.diagnostic_refresh_for_uri(uri);
        self.is_current_generation(refresh.generation())
            .then(|| self.publication(refresh))
    }

    pub(crate) fn open_diagnostic_uris(&self) -> impl Iterator<Item = &Uri> {
        self.documents
            .documents()
            .map(|document| &document.identity().uri)
            .filter(|uri| !self.query_is_schema(uri))
    }

    /// Recompute a publication that was superseded before transport handoff.
    /// In particular, a suppressed close must eventually clear its exact URI.
    pub(crate) fn diagnostic_refresh_for_uri(&self, uri: &Uri) -> DiagnosticRefresh {
        match self.schema_refresh_for_uri(uri) {
            SchemaRefreshOutcome::Silent => {
                // An open alias that lost schema authority must clear its old
                // publication without claiming the current owner's version.
                return DiagnosticRefresh::Clear {
                    uri: uri.clone(),
                    version: None,
                    generation: self.generation,
                };
            }
            SchemaRefreshOutcome::Refreshes(refreshes) => {
                if let Some(refresh) = refreshes.into_iter().find(|refresh| match refresh {
                    DiagnosticRefresh::Publish(diagnostics) => &diagnostics.uri == uri,
                    DiagnosticRefresh::Clear { uri: candidate, .. } => candidate == uri,
                }) {
                    return refresh;
                }
            }
            SchemaRefreshOutcome::NotSchema => {}
        }
        let project = || {
            self.project_diagnostics_all()
                .into_iter()
                .find(|refresh| matches!(refresh, DiagnosticRefresh::Publish(d) if &d.uri == uri))
        };
        if let Some(document) = self.documents.document(uri) {
            if self.is_schema_document_uri(uri) {
                return DiagnosticRefresh::Clear {
                    uri: uri.clone(),
                    version: Some(document.version()),
                    generation: self.generation,
                };
            }
            let manifest = document.is_toml().then(project).flatten();
            return manifest.unwrap_or_else(|| self.publish_open_document(document));
        }
        if let Some(refresh) = project() {
            return refresh;
        }
        if let Some(document) = self.saved.document_by_uri(uri)
            && &document.identity.uri == uri
        {
            return self.publish_saved_document(document);
        }
        DiagnosticRefresh::Clear {
            uri: uri.clone(),
            version: None,
            generation: self.generation,
        }
    }

    pub(crate) fn open_version(&self, uri: &Uri) -> Option<i32> {
        self.documents
            .document(uri)
            .map(|document| document.version())
    }
}
