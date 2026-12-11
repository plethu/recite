use std::collections::BTreeSet;

use lsp_types::{CodeActionParams, CodeActionResponse, CompletionResponse, Hover, Position};
use recite_compiler::authoring::AuthoringQuery;
use recite_compiler::authoring::SchemaSummary;
use recite_core::{DocumentKey, ast::EffectMode};
use recite_ui::UiCatalog;

pub(crate) mod code_action;
mod completion;
mod hover;
mod navigation;
mod outline;
pub(crate) mod schema_hover;

pub(crate) use outline::{OutlineSymbol, document_symbols, folding_ranges, workspace_symbols};

pub(crate) fn completion(
    position: Position,
    key: Option<&DocumentKey>,
    snapshot: &AuthoringQuery<'_>,
    schema: Option<&SchemaSummary>,
    catalog: &UiCatalog,
) -> Option<CompletionResponse> {
    completion::completion(position, key, snapshot, schema, catalog)
}

pub(crate) use code_action::{CodeActionDocument, SchemaCodeActionDocument};

pub(crate) fn code_action(
    params: &CodeActionParams,
    snapshot: &AuthoringQuery<'_>,
    documents: &[CodeActionDocument<'_>],
    schema: Option<SchemaCodeActionDocument>,
    schema_summary: Option<&recite_compiler::authoring::SchemaSummary>,
    catalog: &UiCatalog,
) -> Option<CodeActionResponse> {
    code_action::code_action(params, snapshot, documents, schema, schema_summary, catalog)
}

pub(crate) use navigation::{NavigationDocument, definition, prepare_rename, references, rename};

pub(crate) fn hover(
    position: Position,
    key: &DocumentKey,
    snapshot: &AuthoringQuery<'_>,
    schema: Option<&SchemaSummary>,
    catalog: &UiCatalog,
) -> Option<Hover> {
    hover::hover(position, key, snapshot, schema, catalog)
}

pub(super) fn effect_detail(modes: &BTreeSet<EffectMode>) -> String {
    modes
        .iter()
        .map(|mode| mode.as_str())
        .collect::<Vec<_>>()
        .join(", ")
}
