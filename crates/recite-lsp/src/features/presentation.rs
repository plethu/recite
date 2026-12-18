//! Semantic tokens and inlay hints from the compiler's highlights and editor hints.

use lsp_server::{Message, Request, RequestId};
use lsp_types::request::{InlayHintRefreshRequest, Request as _, SemanticTokensRefresh};
use lsp_types::{
    InitializeParams, InlayHint, InlayHintKind, InlayHintLabel, Range, SemanticToken,
    SemanticTokenType, SemanticTokens, SemanticTokensLegend, TextEdit,
};
use recite_compiler::authoring::{AuthoringQuery, EditorHint, HighlightKind};
use recite_core::{DocumentKey, SourceLineIndex, SourcePosition};
use recite_ui::{MsgId, UiArg, UiArgs, UiCatalog};

use crate::position::{PositionEncoding, indexed_lsp_position_to_source, source_position_to_lsp};

/// Token types in legend order: standard types that common themes colour apart. `decorator` would
/// share the function colour in Neovim.
const LEGEND: [SemanticTokenType; 4] = [
    SemanticTokenType::CLASS,
    SemanticTokenType::FUNCTION,
    SemanticTokenType::ENUM_MEMBER,
    SemanticTokenType::MACRO,
];

/// The legend index of the token type for `kind`.
fn token_type(kind: HighlightKind) -> Option<u32> {
    let token = match kind {
        HighlightKind::Speaker => SemanticTokenType::CLASS,
        HighlightKind::Condition | HighlightKind::Effect => SemanticTokenType::FUNCTION,
        HighlightKind::EnumVariant => SemanticTokenType::ENUM_MEMBER,
        HighlightKind::StableId => SemanticTokenType::MACRO,
        _ => return None,
    };
    u32::try_from(LEGEND.iter().position(|legend| *legend == token)?).ok()
}

pub(crate) fn semantic_tokens_legend() -> SemanticTokensLegend {
    SemanticTokensLegend {
        token_types: LEGEND.to_vec(),
        token_modifiers: Vec::new(),
    }
}

/// The refresh requests a client takes, sent when other documents or the schema change what an
/// open document shows.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct PresentationRefresh {
    inlay_hints: bool,
    semantic_tokens: bool,
}

impl PresentationRefresh {
    pub(crate) fn negotiate(params: &InitializeParams) -> Self {
        let workspace = params.capabilities.workspace.as_ref();
        Self {
            inlay_hints: workspace
                .and_then(|workspace| workspace.inlay_hint.as_ref()?.refresh_support)
                .unwrap_or(false),
            semantic_tokens: workspace
                .and_then(|workspace| workspace.semantic_tokens.as_ref()?.refresh_support)
                .unwrap_or(false),
        }
    }

    /// The requests, with IDs made unique by `serial`.
    pub(crate) fn requests(self, serial: u64) -> impl Iterator<Item = Message> {
        let inlay = self
            .inlay_hints
            .then_some((InlayHintRefreshRequest::METHOD, "inlay-hints"));
        let tokens = self
            .semantic_tokens
            .then_some((SemanticTokensRefresh::METHOD, "semantic-tokens"));
        inlay.into_iter().chain(tokens).map(move |(method, name)| {
            Request::new(
                RequestId::from(format!("recite-refresh-{name}-{serial}")),
                method.to_owned(),
                serde_json::Value::Null,
            )
            .into()
        })
    }
}

/// The document's highlights, encoded relative to the token before each.
pub(crate) fn semantic_tokens(
    query: &AuthoringQuery<'_>,
    key: &DocumentKey,
    encoding: PositionEncoding,
) -> Option<SemanticTokens> {
    let index = query.document(key)?.source_index();
    let mut data = Vec::new();
    let mut previous = lsp_types::Position::new(0, 0);
    for highlight in query.highlights(key) {
        let Some(token_type) = token_type(highlight.kind) else {
            continue;
        };
        let Some(start) = source_position_to_lsp(index, highlight.start, encoding) else {
            continue;
        };
        let Some(end) =
            after(highlight.end).and_then(|end| source_position_to_lsp(index, end, encoding))
        else {
            continue;
        };
        let Some(length) = end.character.checked_sub(start.character) else {
            continue;
        };
        let delta_line = start.line - previous.line;
        data.push(SemanticToken {
            delta_line,
            delta_start: if delta_line == 0 {
                start.character - previous.character
            } else {
                start.character
            },
            length,
            token_type,
            token_modifiers_bitset: 0,
        });
        previous = start;
    }
    Some(SemanticTokens {
        result_id: None,
        data,
    })
}

/// The hints for the lines `range` touches.
pub(crate) fn inlay_hints(
    query: &AuthoringQuery<'_>,
    key: &DocumentKey,
    range: Range,
    catalog: &UiCatalog,
    encoding: PositionEncoding,
) -> Option<Vec<InlayHint>> {
    let index = query.document(key)?.source_index();
    let lines =
        source_line(index, range.start, encoding)?..=source_line(index, range.end, encoding)?;
    let hints = query
        .editor_hints(key, lines)
        .into_iter()
        .filter_map(|hint| {
            let (at, label, kind, insert) = match hint {
                EditorHint::InheritedSpeaker { at, speaker } => {
                    let field = format!("speaker={speaker}");
                    let insert = format!(" {field}");
                    (at, field, InlayHintKind::PARAMETER, Some(insert))
                }
                EditorHint::IncomingLinks { at, count } => {
                    let count = i64::try_from(count).ok()?;
                    let label = catalog.format_args(
                        MsgId::LspInlayIncomingLinks,
                        &UiArgs::from([("count".to_owned(), UiArg::from(count))]),
                    );
                    (at, label, InlayHintKind::TYPE, None)
                }
                _ => return None,
            };
            let position = source_position_to_lsp(index, at, encoding)?;
            // Accepting the hint writes the field it stands for.
            let text_edits = insert.map(|new_text| {
                vec![TextEdit {
                    range: Range::new(position, position),
                    new_text,
                }]
            });
            Some(InlayHint {
                position,
                label: InlayHintLabel::String(label),
                kind: Some(kind),
                text_edits,
                tooltip: None,
                padding_left: Some(true),
                padding_right: None,
                data: None,
            })
        });
    Some(hints.collect())
}

/// The position after an inclusive end.
fn after(end: SourcePosition) -> Option<SourcePosition> {
    SourcePosition::new(end.line(), end.column().checked_add(1)?).ok()
}

/// The one-based source line of an editor position, clamped to the document.
fn source_line(
    index: &SourceLineIndex,
    position: lsp_types::Position,
    encoding: PositionEncoding,
) -> Option<u32> {
    let last = u32::try_from(index.line_count().max(1) - 1).ok()?;
    let clamped = lsp_types::Position::new(position.line.min(last), 0);
    Some(indexed_lsp_position_to_source(index, clamped, encoding)?.line())
}
