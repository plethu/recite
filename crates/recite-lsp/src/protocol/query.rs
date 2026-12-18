use crate::workspace::LspWorkspace;
use lsp_server::{ErrorCode, Request, RequestId, Response};
use lsp_types::request::{
    CodeActionRequest, Completion, DocumentSymbolRequest, FoldingRangeRequest, Formatting,
    GotoDefinition, HoverRequest, InlayHintRequest, PrepareRenameRequest, References, Rename,
    Request as _, SemanticTokensFullRequest, WorkspaceSymbolRequest,
};
use lsp_types::{
    CodeActionParams, CompletionParams, DocumentFormattingParams, DocumentSymbolParams,
    FoldingRangeParams, GotoDefinitionParams, HoverParams, InlayHintParams, ReferenceParams,
    RenameParams, SemanticTokensParams, TextDocumentPositionParams, WorkspaceSymbolParams,
};
use recite_compiler::authoring::CancellationToken;

/// The reply to a request that arrives after the client asked the server to shut down.
pub(crate) const SHUTTING_DOWN: &str = "server is shutting down";

/// The response to request `id` from its query's outcome.
pub(crate) fn response(
    id: RequestId,
    outcome: Result<serde_json::Value, QueryFailure>,
) -> Response {
    match outcome {
        // The value is already JSON; new_ok would traverse and allocate it again.
        Ok(value) => Response {
            id,
            response_result: Ok(value),
        },
        Err(failure) => Response::new_err(id, failure.code, failure.message),
    }
}

/// A query that completed without a result value.
#[derive(Debug, Clone, Eq, PartialEq)]
pub(crate) struct QueryFailure {
    pub(crate) code: i32,
    pub(crate) message: String,
}

impl QueryFailure {
    #[expect(
        clippy::needless_pass_by_value,
        reason = "callers hand over whatever describes the failure, often an error value"
    )]
    fn internal(message: impl ToString) -> Self {
        Self {
            code: ErrorCode::InternalError as i32,
            message: message.to_string(),
        }
    }
}

pub(crate) enum Query {
    Completion(CompletionParams),
    Hover(HoverParams),
    Definition(GotoDefinitionParams),
    References(ReferenceParams),
    PrepareRename(TextDocumentPositionParams),
    Rename(RenameParams),
    CodeAction(CodeActionParams),
    FoldingRange(FoldingRangeParams),
    DocumentSymbol(DocumentSymbolParams),
    Formatting(DocumentFormattingParams),
    WorkspaceSymbol(WorkspaceSymbolParams),
    SemanticTokens(SemanticTokensParams),
    InlayHint(InlayHintParams),
}

impl Query {
    pub(crate) fn parse(request: Request) -> Result<Self, Box<Response>> {
        let id = request.id.clone();
        let parsed = match request.method.as_str() {
            Completion::METHOD => request
                .extract(Completion::METHOD)
                .map(|(_, p)| Self::Completion(p)),
            HoverRequest::METHOD => request
                .extract(HoverRequest::METHOD)
                .map(|(_, p)| Self::Hover(p)),
            GotoDefinition::METHOD => request
                .extract(GotoDefinition::METHOD)
                .map(|(_, p)| Self::Definition(p)),
            References::METHOD => request
                .extract(References::METHOD)
                .map(|(_, p)| Self::References(p)),
            PrepareRenameRequest::METHOD => request
                .extract(PrepareRenameRequest::METHOD)
                .map(|(_, p)| Self::PrepareRename(p)),
            Rename::METHOD => request
                .extract(Rename::METHOD)
                .map(|(_, p)| Self::Rename(p)),
            CodeActionRequest::METHOD => request
                .extract(CodeActionRequest::METHOD)
                .map(|(_, p)| Self::CodeAction(p)),
            FoldingRangeRequest::METHOD => request
                .extract(FoldingRangeRequest::METHOD)
                .map(|(_, p)| Self::FoldingRange(p)),
            DocumentSymbolRequest::METHOD => request
                .extract(DocumentSymbolRequest::METHOD)
                .map(|(_, p)| Self::DocumentSymbol(p)),
            Formatting::METHOD => request
                .extract(Formatting::METHOD)
                .map(|(_, p)| Self::Formatting(p)),
            WorkspaceSymbolRequest::METHOD => request
                .extract(WorkspaceSymbolRequest::METHOD)
                .map(|(_, p)| Self::WorkspaceSymbol(p)),
            SemanticTokensFullRequest::METHOD => request
                .extract(SemanticTokensFullRequest::METHOD)
                .map(|(_, p)| Self::SemanticTokens(p)),
            InlayHintRequest::METHOD => request
                .extract(InlayHintRequest::METHOD)
                .map(|(_, p)| Self::InlayHint(p)),
            _ => {
                return Err(Box::new(Response::new_err(
                    id,
                    ErrorCode::MethodNotFound as i32,
                    format!("unsupported request method {}", request.method),
                )));
            }
        };
        parsed.map_err(|error| {
            Box::new(Response::new_err(
                id,
                ErrorCode::InvalidParams as i32,
                error.to_string(),
            ))
        })
    }

    /// The document the query reads, or `None` for one that reads every project.
    #[cfg(feature = "stdio")]
    pub(crate) fn uri(&self) -> Option<&lsp_types::Uri> {
        Some(match self {
            Self::Completion(p) => &p.text_document_position.text_document.uri,
            Self::Hover(p) => &p.text_document_position_params.text_document.uri,
            Self::Definition(p) => &p.text_document_position_params.text_document.uri,
            Self::References(p) => &p.text_document_position.text_document.uri,
            Self::PrepareRename(p) => &p.text_document.uri,
            Self::Rename(p) => &p.text_document_position.text_document.uri,
            Self::CodeAction(p) => &p.text_document.uri,
            Self::FoldingRange(p) => &p.text_document.uri,
            Self::DocumentSymbol(p) => &p.text_document.uri,
            Self::Formatting(p) => &p.text_document.uri,
            Self::SemanticTokens(p) => &p.text_document.uri,
            Self::InlayHint(p) => &p.text_document.uri,
            Self::WorkspaceSymbol(_) => return None,
        })
    }

    pub(crate) fn execute(
        &self,
        workspace: &LspWorkspace,
        control: &CancellationToken,
    ) -> Result<serde_json::Value, QueryFailure> {
        control.checkpoint().map_err(QueryFailure::internal)?;
        let result = match self {
            Self::Completion(p) => serde_json::to_value(
                workspace.completion_with_control(
                    &p.text_document_position.text_document.uri,
                    p.text_document_position.position,
                    p.context
                        .as_ref()
                        .and_then(|context| context.trigger_character.as_deref()),
                    control,
                ),
            ),
            Self::Hover(p) => serde_json::to_value(workspace.hover_with_control(
                &p.text_document_position_params.text_document.uri,
                p.text_document_position_params.position,
                control,
            )),
            Self::Definition(p) => serde_json::to_value(workspace.definition_with_control(
                &p.text_document_position_params.text_document.uri,
                p.text_document_position_params.position,
                control,
            )),
            Self::References(p) => serde_json::to_value(workspace.references_with_control(
                &p.text_document_position.text_document.uri,
                p.text_document_position.position,
                p.context.include_declaration,
                control,
            )),
            Self::PrepareRename(p) => serde_json::to_value(workspace.prepare_rename_with_control(
                &p.text_document.uri,
                p.position,
                control,
            )),
            Self::Rename(p) => match workspace.rename_with_control(
                &p.text_document_position.text_document.uri,
                p.text_document_position.position,
                &p.new_name,
                control,
            ) {
                Ok(edit) => serde_json::to_value(edit),
                // A refused rename is the author's to fix, not a server fault.
                Err(refusal) => {
                    return Err(QueryFailure {
                        code: ErrorCode::RequestFailed as i32,
                        message: refusal.message,
                    });
                }
            },
            Self::CodeAction(p) => {
                serde_json::to_value(workspace.code_action_with_control(p, control))
            }
            Self::FoldingRange(p) => {
                serde_json::to_value(workspace.folding_ranges(&p.text_document.uri))
            }
            Self::DocumentSymbol(p) => {
                serde_json::to_value(workspace.document_symbols(&p.text_document.uri))
            }
            Self::Formatting(p) => match workspace.formatting(&p.text_document.uri) {
                Ok(edits) => serde_json::to_value(edits),
                Err(message) => {
                    return Err(QueryFailure {
                        code: ErrorCode::RequestFailed as i32,
                        message,
                    });
                }
            },
            Self::WorkspaceSymbol(p) => {
                serde_json::to_value(workspace.workspace_symbols_with_control(&p.query, control))
            }
            Self::SemanticTokens(p) => serde_json::to_value(
                workspace.semantic_tokens_with_control(&p.text_document.uri, control),
            ),
            Self::InlayHint(p) => serde_json::to_value(workspace.inlay_hints_with_control(
                &p.text_document.uri,
                p.range,
                control,
            )),
        };
        control.checkpoint().map_err(QueryFailure::internal)?;
        result.map_err(QueryFailure::internal)
    }
}
