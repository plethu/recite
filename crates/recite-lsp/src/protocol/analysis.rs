//! What both servers do with a workspace after editor input: apply it, then publish the
//! diagnostics of each URI it touched, once each, in first-named order.

use lsp_types::{PublishDiagnosticsParams, Uri};

use super::Update;
use crate::workspace::LspWorkspace;

/// Why a workspace can't take editor input. Either way the server can't go on with it.
#[derive(Debug, thiserror::Error)]
pub(crate) enum AnalysisError {
    #[error("accepted editor input was rejected by workspace analysis")]
    RejectedInput,
    #[error(transparent)]
    Interrupted(#[from] recite_compiler::authoring::Interrupted),
    #[error(transparent)]
    Authoring(#[from] recite_compiler::authoring::AuthoringError),
    #[error("diagnostic projection failed: {0}")]
    Projection(String),
}

/// Add `uri` to the URIs waiting to publish, unless it is already waiting.
pub(crate) fn remember_uri(uris: &mut Vec<Uri>, uri: Uri) {
    if !uris.contains(&uri) {
        uris.push(uri);
    }
}

/// The URIs a client hears about when a workspace starts: its project and schema diagnostics.
pub(crate) fn startup_uris(workspace: &LspWorkspace) -> Vec<Uri> {
    let mut uris = Vec::new();
    for refresh in workspace
        .project_diagnostics_all()
        .into_iter()
        .chain(workspace.schema_diagnostics_all())
    {
        remember_uri(&mut uris, refresh.into_uri());
    }
    uris
}

/// Apply `update`, returning the URIs whose diagnostics it changed.
pub(crate) fn apply(
    update: &Update,
    workspace: &mut LspWorkspace,
) -> Result<Vec<Uri>, AnalysisError> {
    let uris = update.apply(workspace);
    if update.is_applied(workspace) {
        Ok(uris)
    } else {
        Err(AnalysisError::RejectedInput)
    }
}

/// The notification for `uri`'s diagnostics as they stand, or `None` when they belong to a
/// snapshot that has since been replaced.
pub(crate) fn publication(
    workspace: &LspWorkspace,
    uri: &Uri,
) -> Result<Option<PublishDiagnosticsParams>, AnalysisError> {
    workspace
        .current_publication(uri)
        .transpose()
        .map_err(|error| AnalysisError::Projection(error.to_string()))
}
