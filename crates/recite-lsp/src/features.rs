use std::collections::BTreeSet;

use lsp_types::{Hover, Position};
use recite_compiler::authoring::AuthoringQuery;
use recite_compiler::authoring::SchemaSummary;
use recite_core::{DocumentKey, ast::EffectMode};
use recite_ui::UiCatalog;

use crate::position::PositionEncoding;

pub(crate) mod code_action;
mod completion;
mod formatting;
mod hover;
mod navigation;
mod outline;
mod presentation;
pub(crate) mod schema_hover;

pub(crate) use outline::{OutlineSymbol, document_symbols, folding_ranges, workspace_symbols};
#[cfg(feature = "stdio")]
pub(crate) use presentation::PresentationRefresh;
pub(crate) use presentation::{inlay_hints, semantic_tokens, semantic_tokens_legend};

pub(crate) use completion::completion;
pub(crate) use formatting::{FormatterRefused, formatting};

pub(crate) use code_action::{CodeActionDocument, SchemaCodeActionDocument, code_action};

pub(crate) use navigation::{NavigationDocument, definition, prepare_rename, references};

pub(crate) fn hover(
    position: Position,
    key: &DocumentKey,
    snapshot: &AuthoringQuery<'_>,
    schema: Option<&SchemaSummary>,
    catalog: &UiCatalog,
    encoding: PositionEncoding,
) -> Option<Hover> {
    hover::hover(position, key, snapshot, schema, catalog, encoding)
}

pub(super) fn effect_detail(modes: &BTreeSet<EffectMode>) -> String {
    modes
        .iter()
        .map(|mode| mode.as_str())
        .collect::<Vec<_>>()
        .join(", ")
}
