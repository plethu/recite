use crate::workspace::{DiagnosticRefresh, LspWorkspace, WorkspaceChangeResult};
use lsp_server::Notification;
use lsp_types::notification::{
    DidChangeTextDocument, DidChangeWatchedFiles, DidCloseTextDocument, DidOpenTextDocument,
    DidSaveTextDocument, Notification as _,
};
use lsp_types::{
    DidChangeTextDocumentParams, DidChangeWatchedFilesParams, DidCloseTextDocumentParams,
    DidOpenTextDocumentParams, DidSaveTextDocumentParams, Uri,
};
#[cfg(feature = "stdio")]
use recite_build::save_impact::{ImpactBatch, Trigger};

#[derive(Clone)]
pub(crate) enum Update {
    Open(DidOpenTextDocumentParams),
    Change(DidChangeTextDocumentParams),
    Save(DidSaveTextDocumentParams),
    Close(DidCloseTextDocumentParams),
    Watch(DidChangeWatchedFilesParams),
    /// Findings from the save-impact worker.
    #[cfg(feature = "stdio")]
    SaveImpact(std::sync::Arc<ImpactBatch>),
}
impl Update {
    pub(crate) fn parse(notification: Notification) -> Option<Self> {
        match notification.method.as_str() {
            DidOpenTextDocument::METHOD => notification
                .extract(DidOpenTextDocument::METHOD)
                .ok()
                .map(Self::Open),
            DidChangeTextDocument::METHOD => notification
                .extract(DidChangeTextDocument::METHOD)
                .ok()
                .map(Self::Change),
            DidSaveTextDocument::METHOD => notification
                .extract(DidSaveTextDocument::METHOD)
                .ok()
                .map(Self::Save),
            DidCloseTextDocument::METHOD => notification
                .extract(DidCloseTextDocument::METHOD)
                .ok()
                .map(Self::Close),
            DidChangeWatchedFiles::METHOD => notification
                .extract(DidChangeWatchedFiles::METHOD)
                .ok()
                .map(Self::Watch),
            _ => None,
        }
    }
    /// Files whose project's save impact this update may change.
    #[cfg(feature = "stdio")]
    pub(crate) fn save_impact_triggers(&self) -> Vec<(std::path::PathBuf, Trigger)> {
        let saved =
            |uri: &Uri| crate::paths::uri_to_file_path(uri).map(|path| (path, Trigger::Saved));
        match self {
            Self::Save(p) => saved(&p.text_document.uri).into_iter().collect(),
            Self::Open(p) => crate::paths::uri_to_file_path(&p.text_document.uri)
                .map(|path| (path, Trigger::Opened))
                .into_iter()
                .collect(),
            Self::Watch(p) => p
                .changes
                .iter()
                .filter_map(|event| saved(&event.uri))
                .collect(),
            Self::Change(_) | Self::Close(_) | Self::SaveImpact(_) => Vec::new(),
        }
    }
    #[cfg(feature = "stdio")]
    pub(crate) fn changed_uri(&self) -> Option<&Uri> {
        match self {
            Self::Change(p) => Some(&p.text_document.uri),
            _ => None,
        }
    }
    pub(crate) fn is_applied(&self, workspace: &LspWorkspace) -> bool {
        match self {
            Self::Open(p) => {
                workspace.open_version(&p.text_document.uri) == Some(p.text_document.version)
            }
            Self::Change(p) => {
                workspace.open_version(&p.text_document.uri) == Some(p.text_document.version)
            }
            Self::Close(p) => workspace.open_version(&p.text_document.uri).is_none(),
            _ => true,
        }
    }
    pub(crate) fn apply(&self, workspace: &mut LspWorkspace) -> Vec<Uri> {
        let refreshes = match self {
            Self::Open(p) => workspace.open_refreshes(
                &p.text_document.uri,
                p.text_document.version,
                p.text_document.text.clone(),
            ),
            Self::Change(p) => match workspace.change(
                &p.text_document.uri,
                p.text_document.version,
                p.content_changes.clone(),
            ) {
                WorkspaceChangeResult::Accepted(refresh) => vec![refresh],
                WorkspaceChangeResult::AcceptedRefreshes(refreshes) => refreshes,
                _ => Vec::new(),
            },
            Self::Save(p) => {
                workspace.catalog_file_changed(&p.text_document.uri);
                if let Some(refresh) = workspace.save_schema(&p.text_document.uri) {
                    vec![refresh]
                } else {
                    workspace.save(p.text_document.uri.clone())
                }
            }
            Self::Close(p) => workspace.close(p.text_document.uri.clone()),
            Self::Watch(p) => p
                .changes
                .iter()
                .flat_map(|event| {
                    workspace.catalog_file_changed(&event.uri);
                    workspace.refresh_watched_uri(&event.uri)
                })
                .collect(),
            #[cfg(feature = "stdio")]
            Self::SaveImpact(batch) => {
                let mut uris = workspace.apply_save_impact(batch);
                uris.extend(workspace.open_diagnostic_uris().cloned());
                return uris;
            }
        };
        // Update results identify invalidations only. Diagnostics belong to
        // the final candidate, after every accepted update has been applied.
        let mut uris = refreshes
            .into_iter()
            .map(DiagnosticRefresh::into_uri)
            .collect::<Vec<_>>();
        uris.extend(workspace.open_diagnostic_uris().cloned());
        uris
    }
}
