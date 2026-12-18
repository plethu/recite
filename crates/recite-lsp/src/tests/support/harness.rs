use std::thread::{self, JoinHandle};

use lsp_server::{Connection, Message, Notification, Request, RequestId, Response};
use lsp_types::notification::{
    DidChangeTextDocument, DidCloseTextDocument, DidOpenTextDocument, DidSaveTextDocument, Exit,
    Initialized, LogMessage, Notification as LspNotification, PublishDiagnostics,
};
use lsp_types::request::{
    CodeActionRequest, Completion, GotoDefinition, HoverRequest, PrepareRenameRequest, References,
    Rename, Request as LspRequest, Shutdown,
};
use lsp_types::{CodeActionParams, CodeActionResponse, RenameParams};
use lsp_types::{
    CompletionParams, CompletionResponse, DidChangeTextDocumentParams, DidCloseTextDocumentParams,
    DidOpenTextDocumentParams, DidSaveTextDocumentParams, GotoDefinitionParams,
    GotoDefinitionResponse, Hover, HoverParams, InitializeResult, Location, LogMessageParams,
    MessageType, PartialResultParams, Position, PrepareRenameResponse, PublishDiagnosticsParams,
    ReferenceContext, ReferenceParams, TextDocumentContentChangeEvent, TextDocumentIdentifier,
    TextDocumentItem, TextDocumentPositionParams, Uri, VersionedTextDocumentIdentifier,
    WorkDoneProgressParams, WorkspaceEdit,
};
use recite_config::UiLocale;
use recite_ui::{DEFAULT_RESOURCE, UiCatalog};
use serde::Serialize;
use serde_json::{Value, json};

use crate::server::{ServerError, run_connection};

pub(in crate::tests) struct Harness {
    client: Connection,
    server: JoinHandle<Result<(), ServerError>>,
    next_id: i32,
}

impl Harness {
    pub(in crate::tests) fn start() -> Self {
        Self::start_offering(&["utf-8", "utf-16"])
    }

    /// A client that lists these position encodings at initialize.
    pub(in crate::tests) fn start_offering(encodings: &[&str]) -> Self {
        Self::start_with_result(json!({
            "capabilities": {
                "general": {
                    "positionEncodings": encodings
                }
            }
        }))
        .0
    }

    pub(in crate::tests) fn start_with_result(params: Value) -> (Self, InitializeResult) {
        let (server_connection, client) = Connection::memory();
        let server = thread::spawn(move || run_connection(server_connection));
        Self::finish_start(params, client, server)
    }

    pub(in crate::tests) fn start_with_result_and_resource(
        params: Value,
        locale: &str,
        resource: String,
    ) -> (Self, InitializeResult) {
        let (server_connection, client) = Connection::memory();
        let locale = locale.to_owned();
        let server = thread::spawn(move || {
            let requested = UiLocale::parse(&locale)
                .expect("test locale is valid")
                .resolve();
            let catalog = UiCatalog::from_resources(
                requested,
                [
                    (
                        "en-US".parse().expect("English locale is valid"),
                        DEFAULT_RESOURCE.to_owned(),
                    ),
                    (
                        UiLocale::parse(&locale)
                            .expect("test locale is valid")
                            .resolve(),
                        resource,
                    ),
                ],
            )
            .expect("test catalog is complete");
            crate::server::run_connection_with_catalog(server_connection, catalog)
        });
        Self::finish_start(params, client, server)
    }

    pub(in crate::tests) fn finish_start(
        params: Value,
        client: Connection,
        server: JoinHandle<Result<(), ServerError>>,
    ) -> (Self, InitializeResult) {
        let mut harness = Self {
            client,
            server,
            next_id: 1,
        };
        let result = harness.initialize(params);
        (harness, result)
    }

    pub(in crate::tests) fn send_initialized(&self) {
        self.send_notification(Initialized::METHOD, ());
    }

    pub(in crate::tests) fn send_notification(&self, method: &str, params: impl Serialize) {
        self.send(Message::Notification(Notification {
            method: method.to_owned(),
            params: to_value(params),
        }));
    }

    pub(in crate::tests) fn recv_publish_diagnostics(&self) -> PublishDiagnosticsParams {
        self.recv_publish_diagnostics_within(std::time::Duration::from_secs(1))
    }

    /// For publications that first build a prose checker, which takes
    /// seconds in unoptimised test builds.
    pub(in crate::tests) fn recv_publish_diagnostics_within(
        &self,
        timeout: std::time::Duration,
    ) -> PublishDiagnosticsParams {
        match self.client.receiver.recv_timeout(timeout) {
            Ok(Message::Notification(notification)) => {
                assert_eq!(notification.method, PublishDiagnostics::METHOD);
                from_value(notification.params)
            }
            Ok(other) => panic!("expected diagnostics notification, got {other:?}"),
            Err(error) => panic!("timed out or failed waiting for diagnostics: {error}"),
        }
    }

    /// The next notification of any kind, for publications that arrive after
    /// background work.
    pub(in crate::tests) fn recv_notification_within(
        &self,
        timeout: std::time::Duration,
    ) -> Notification {
        match self.client.receiver.recv_timeout(timeout) {
            Ok(Message::Notification(notification)) => notification,
            Ok(other) => panic!("expected a notification, got {other:?}"),
            Err(error) => panic!("timed out or failed waiting for a notification: {error}"),
        }
    }

    /// The next message, whatever it is.
    pub(in crate::tests) fn recv_within(&self, timeout: std::time::Duration) -> Message {
        self.client
            .receiver
            .recv_timeout(timeout)
            .unwrap_or_else(|error| panic!("timed out or failed waiting for a message: {error}"))
    }

    pub(in crate::tests) fn assert_no_message(&self) {
        for _ in 0..10 {
            if let Ok(message) = self.client.receiver.try_recv() {
                panic!("expected no server message, got {message:?}");
            }
            thread::sleep(std::time::Duration::from_millis(5));
        }
    }

    pub(in crate::tests) fn did_open(&self, uri: Uri, version: i32, text: &str) {
        self.send_notification(
            DidOpenTextDocument::METHOD,
            DidOpenTextDocumentParams {
                text_document: TextDocumentItem {
                    uri,
                    language_id: "recite".to_owned(),
                    version,
                    text: text.to_owned(),
                },
            },
        );
    }

    pub(in crate::tests) fn did_change(
        &self,
        uri: Uri,
        version: i32,
        changes: Vec<TextDocumentContentChangeEvent>,
    ) {
        self.send_notification(
            DidChangeTextDocument::METHOD,
            DidChangeTextDocumentParams {
                text_document: VersionedTextDocumentIdentifier { uri, version },
                content_changes: changes,
            },
        );
    }

    pub(in crate::tests) fn did_close(&self, uri: Uri) {
        self.send_notification(
            DidCloseTextDocument::METHOD,
            DidCloseTextDocumentParams {
                text_document: TextDocumentIdentifier { uri },
            },
        );
    }

    pub(in crate::tests) fn did_save(&self, uri: Uri) {
        self.send_notification(
            DidSaveTextDocument::METHOD,
            DidSaveTextDocumentParams {
                text_document: TextDocumentIdentifier { uri },
                text: None,
            },
        );
    }

    pub(in crate::tests) fn completion(
        &mut self,
        uri: Uri,
        position: Position,
    ) -> Option<CompletionResponse> {
        let id = self.next_request_id();
        self.send(Message::Request(Request {
            id,
            method: Completion::METHOD.to_owned(),
            params: to_value(CompletionParams {
                text_document_position: TextDocumentPositionParams {
                    text_document: TextDocumentIdentifier { uri },
                    position,
                },
                work_done_progress_params: WorkDoneProgressParams::default(),
                partial_result_params: PartialResultParams::default(),
                context: None,
            }),
        }));
        self.recv_response_result()
    }

    pub(in crate::tests) fn hover(&mut self, uri: Uri, position: Position) -> Option<Hover> {
        self.request::<HoverRequest>(HoverParams {
            text_document_position_params: TextDocumentPositionParams {
                text_document: TextDocumentIdentifier { uri },
                position,
            },
            work_done_progress_params: WorkDoneProgressParams::default(),
        })
    }

    pub(in crate::tests) fn definition(
        &mut self,
        uri: Uri,
        position: Position,
    ) -> Option<GotoDefinitionResponse> {
        let id = self.next_request_id();
        self.send(Message::Request(Request {
            id,
            method: GotoDefinition::METHOD.to_owned(),
            params: to_value(GotoDefinitionParams {
                text_document_position_params: TextDocumentPositionParams {
                    text_document: TextDocumentIdentifier { uri },
                    position,
                },
                work_done_progress_params: WorkDoneProgressParams::default(),
                partial_result_params: PartialResultParams::default(),
            }),
        }));
        self.recv_response_result()
    }

    pub(in crate::tests) fn references(
        &mut self,
        uri: Uri,
        position: Position,
        include_declaration: bool,
    ) -> Option<Vec<Location>> {
        let id = self.next_request_id();
        self.send(Message::Request(Request {
            id,
            method: References::METHOD.to_owned(),
            params: to_value(ReferenceParams {
                text_document_position: TextDocumentPositionParams {
                    text_document: TextDocumentIdentifier { uri },
                    position,
                },
                work_done_progress_params: WorkDoneProgressParams::default(),
                partial_result_params: PartialResultParams::default(),
                context: ReferenceContext {
                    include_declaration,
                },
            }),
        }));
        self.recv_response_result()
    }

    pub(in crate::tests) fn prepare_rename(
        &mut self,
        uri: Uri,
        position: Position,
    ) -> Option<PrepareRenameResponse> {
        let id = self.next_request_id();
        self.send(Message::Request(Request {
            id,
            method: PrepareRenameRequest::METHOD.to_owned(),
            params: to_value(TextDocumentPositionParams {
                text_document: TextDocumentIdentifier { uri },
                position,
            }),
        }));
        self.recv_response_result()
    }

    pub(in crate::tests) fn rename(
        &mut self,
        uri: Uri,
        position: Position,
        new_name: &str,
    ) -> Option<WorkspaceEdit> {
        self.send_rename(uri, position, new_name);
        self.recv_response_result()
    }

    /// Sends a rename that the server must refuse, returning its error.
    pub(in crate::tests) fn rename_error(
        &mut self,
        uri: Uri,
        position: Position,
        new_name: &str,
    ) -> lsp_server::ResponseError {
        self.send_rename(uri, position, new_name);
        let response = self.recv_response();
        match response.response_result {
            Err(error) => error,
            Ok(result) => panic!("rename succeeded: {result:?}"),
        }
    }

    fn send_rename(&mut self, uri: Uri, position: Position, new_name: &str) {
        let id = self.next_request_id();
        self.send(Message::Request(Request {
            id,
            method: Rename::METHOD.to_owned(),
            params: to_value(RenameParams {
                text_document_position: TextDocumentPositionParams {
                    text_document: TextDocumentIdentifier { uri },
                    position,
                },
                new_name: new_name.to_owned(),
                work_done_progress_params: WorkDoneProgressParams::default(),
            }),
        }));
    }

    /// Sends any request and waits for its result.
    pub(in crate::tests) fn request<R: LspRequest>(&mut self, params: R::Params) -> R::Result {
        let id = self.next_request_id();
        self.send(Message::Request(Request {
            id,
            method: R::METHOD.to_owned(),
            params: to_value(params),
        }));
        self.recv_response_result()
    }

    pub(in crate::tests) fn code_action(
        &mut self,
        params: CodeActionParams,
    ) -> Option<CodeActionResponse> {
        self.request::<CodeActionRequest>(params)
    }

    pub(in crate::tests) fn raw_request_response(
        &mut self,
        method: &str,
        params: Value,
    ) -> Response {
        let id = self.next_request_id();
        self.send(Message::Request(Request {
            id,
            method: method.to_owned(),
            params,
        }));
        self.recv_response()
    }

    pub(in crate::tests) fn finish(self) {
        self.shutdown(Self::recv_response);
    }

    /// Shuts down while background work may still publish diagnostics.
    pub(in crate::tests) fn finish_after_publications(self) {
        self.shutdown(|this| {
            loop {
                match this.client.receiver.recv() {
                    Ok(Message::Response(response)) => return response,
                    Ok(Message::Notification(_)) => {}
                    Ok(other) => panic!("expected response, got {other:?}"),
                    Err(error) => panic!("failed to receive response: {error}"),
                }
            }
        });
    }

    fn shutdown(self, response: impl FnOnce(&Self) -> Response) {
        let mut this = self;
        let id = this.next_request_id();
        this.send(Message::Request(Request {
            id,
            method: Shutdown::METHOD.to_owned(),
            params: Value::Null,
        }));
        let response = response(&this);
        assert!(response.response_result.is_ok());
        this.send_notification(Exit::METHOD, ());

        match this.server.join() {
            Ok(Ok(())) => {}
            Ok(Err(error)) => panic!("server returned error: {error}"),
            Err(_) => panic!("server thread panicked"),
        }
    }

    pub(in crate::tests) fn exit_without_shutdown(self) -> Result<(), ServerError> {
        self.send_notification(Exit::METHOD, ());
        match self.server.join() {
            Ok(result) => result,
            Err(_) => panic!("server thread panicked"),
        }
    }

    fn initialize(&mut self, params: Value) -> InitializeResult {
        let id = self.next_request_id();
        self.send(Message::Request(Request {
            id,
            method: "initialize".to_owned(),
            params,
        }));
        let response = self.recv_response();
        let result = match response.response_result {
            Ok(result) => result,
            Err(error) => panic!("initialize failed: {error:?}"),
        };
        let result = from_value::<InitializeResult>(result);
        self.send_initialized();
        result
    }

    fn next_request_id(&mut self) -> RequestId {
        let id = self.next_id;
        self.next_id = self.next_id.saturating_add(1);
        RequestId::from(id)
    }

    fn send(&self, message: Message) {
        if let Err(error) = self.client.sender.send(message) {
            panic!("failed to send client message: {error}");
        }
    }

    fn recv_response(&self) -> Response {
        match self.client.receiver.recv() {
            Ok(Message::Response(response)) => response,
            Ok(other) => panic!("expected response, got {other:?}"),
            Err(error) => panic!("failed to receive response: {error}"),
        }
    }

    fn recv_response_result<T: serde::de::DeserializeOwned>(&self) -> T {
        let response = self.recv_response();
        match response.response_result {
            Ok(result) => from_value(result),
            Err(error) => panic!("request failed: {error:?}"),
        }
    }

    pub(in crate::tests) fn recv_log_message(&self) -> LogMessageParams {
        match self
            .client
            .receiver
            .recv_timeout(std::time::Duration::from_secs(1))
        {
            Ok(Message::Notification(notification)) => {
                assert_eq!(notification.method, LogMessage::METHOD);
                let params: LogMessageParams = from_value(notification.params);
                assert_eq!(params.typ, MessageType::WARNING);
                params
            }
            Ok(other) => panic!("expected log message notification, got {other:?}"),
            Err(error) => panic!("timed out or failed waiting for log message: {error}"),
        }
    }
}

fn from_value<T: serde::de::DeserializeOwned>(value: Value) -> T {
    match serde_json::from_value(value) {
        Ok(value) => value,
        Err(error) => panic!("failed to deserialize test value: {error}"),
    }
}

fn to_value(value: impl Serialize) -> Value {
    match serde_json::to_value(value) {
        Ok(value) => value,
        Err(error) => panic!("failed to serialize test value: {error}"),
    }
}
