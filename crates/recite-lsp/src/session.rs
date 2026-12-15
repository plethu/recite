//! The language server for a host without threads or a process boundary, such as a browser
//! worker: it answers each message on the caller's thread before taking the next. Updates, queries
//! and diagnostics are the stdio server's own; only the scheduling differs.

use std::sync::Arc;

use lsp_server::{ErrorCode, Message, Notification, Request, RequestId, Response};
use lsp_types::notification::{Notification as _, PublishDiagnostics};
use lsp_types::request::{Initialize, Request as _, Shutdown};
use lsp_types::{InitializeParams, Uri};
use recite_compiler::authoring::CancellationToken;
use recite_ui::UiCatalog;

use crate::capabilities::initialize_result;
use crate::position::PositionEncoding;
use crate::protocol::{
    AnalysisError, Documents, Query, SHUTTING_DOWN, Update, apply, publication, remember_uri,
    response, startup_uris,
};
use crate::workspace::{LspWorkspace, WorkspaceConfig};

enum State {
    Uninitialized,
    Running {
        workspace: Box<LspWorkspace>,
        documents: Documents,
    },
    ShutDown,
}

/// The session's workspace couldn't take the client's input. Like the stdio server after a failed
/// analysis, it answers nothing more; start another.
#[derive(Debug, thiserror::Error)]
#[error(transparent)]
pub struct SessionError(AnalysisError);

/// One client's language server, driven a message at a time.
pub struct Session {
    catalog: Arc<UiCatalog>,
    state: State,
}

impl Session {
    #[must_use]
    pub fn new(catalog: UiCatalog) -> Self {
        Self {
            catalog: Arc::new(catalog),
            state: State::Uninitialized,
        }
    }

    /// Answer one JSON-RPC message, returning the response and any notifications it causes, each
    /// as JSON. A message that isn't JSON-RPC has no answer.
    ///
    /// # Errors
    ///
    /// The workspace couldn't take the message. The session then answers only that it has shut
    /// down.
    pub fn handle(&mut self, message: &str) -> Result<Vec<String>, SessionError> {
        let replies = match serde_json::from_str::<Message>(message) {
            Ok(Message::Request(request)) => self.request(request),
            Ok(Message::Notification(notification)) => self.notification(notification),
            Ok(Message::Response(_)) | Err(_) => Ok(Vec::new()),
        };
        let replies = replies.map_err(|error| {
            self.state = State::ShutDown;
            SessionError(error)
        })?;
        Ok(replies
            .into_iter()
            .filter_map(|reply| serde_json::to_string(&reply).ok())
            .collect())
    }

    fn request(&mut self, request: Request) -> Result<Vec<Message>, AnalysisError> {
        let id = request.id.clone();
        Ok(match (&mut self.state, request.method.as_str()) {
            (State::Uninitialized, Initialize::METHOD) => return self.initialize(request),
            (State::Uninitialized, _) => vec![failure(
                id,
                ErrorCode::ServerNotInitialized,
                "initialize first",
            )],
            (State::Running { .. }, Shutdown::METHOD) => {
                self.state = State::ShutDown;
                vec![Response::new_ok(id, ()).into()]
            }
            (State::Running { workspace, .. }, _) => vec![
                match Query::parse(request) {
                    Ok(query) => response(id, query.execute(workspace, &CancellationToken::new())),
                    Err(response) => *response,
                }
                .into(),
            ],
            (State::ShutDown, _) => vec![failure(id, ErrorCode::InvalidRequest, SHUTTING_DOWN)],
        })
    }

    fn initialize(&mut self, request: Request) -> Result<Vec<Message>, AnalysisError> {
        let params = serde_json::from_value::<InitializeParams>(request.params).unwrap_or_default();
        let workspace = match LspWorkspace::with_control(
            WorkspaceConfig::from_initialize_params(&params),
            Arc::clone(&self.catalog),
            CancellationToken::new(),
        ) {
            Ok(workspace) => workspace,
            Err(error) => {
                return Ok(vec![failure(
                    request.id,
                    ErrorCode::InternalError,
                    &error.to_string(),
                )]);
            }
        };
        let mut replies = vec![Response::new_ok(request.id, initialize_result(&params)).into()];
        replies.extend(publications(&workspace, startup_uris(&workspace))?);
        self.state = State::Running {
            workspace: Box::new(workspace),
            documents: Documents::new(PositionEncoding::negotiate(&params)),
        };
        Ok(replies)
    }

    fn notification(&mut self, notification: Notification) -> Result<Vec<Message>, AnalysisError> {
        let State::Running {
            workspace,
            documents,
        } = &mut self.state
        else {
            return Ok(Vec::new());
        };
        let Some(mut update) = Update::parse(notification) else {
            return Ok(Vec::new());
        };
        if !documents.accept(&mut update) {
            return Ok(Vec::new());
        }
        let uris = apply(&update, workspace)?;
        publications(workspace, uris)
    }
}

fn failure(id: RequestId, code: ErrorCode, message: &str) -> Message {
    Response::new_err(id, code as i32, message.to_owned()).into()
}

/// The diagnostics notification for each URI, once each, in first-named order.
fn publications(
    workspace: &LspWorkspace,
    uris: impl IntoIterator<Item = Uri>,
) -> Result<Vec<Message>, AnalysisError> {
    let mut named = Vec::new();
    for uri in uris {
        remember_uri(&mut named, uri);
    }
    let mut messages = Vec::new();
    for uri in &named {
        if let Some(params) = publication(workspace, uri)? {
            messages.push(Notification::new(PublishDiagnostics::METHOD.to_owned(), params).into());
        }
    }
    Ok(messages)
}

#[cfg(test)]
mod tests;
