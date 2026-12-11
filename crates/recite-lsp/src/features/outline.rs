//! Folding ranges, document symbols and workspace symbols from a source file's outline.

use lsp_types::{FoldingRange, FoldingRangeKind, Range, SymbolKind, Uri};
use recite_compiler::authoring::{
    AuthoringQuery, QueryResult, SymbolIdentity, SymbolKind as AuthoringKind, SymbolLocation,
    SymbolQueryOptions, SymbolRole,
};
use recite_core::DocumentKey;
use recite_parser::{OutlineItem, OutlineKind, source_outline};
use serde::Serialize;

use super::navigation::location_for_symbol;
use crate::position::{DocumentLines, PositionEncoding};

/// Every block and branch that spans more than its header, and every line or choice with more
/// than its header and one line of prose.
pub(crate) fn folding_ranges(text: &str) -> Vec<FoldingRange> {
    let mut ranges = Vec::new();
    for item in source_outline(text) {
        item.visit(&mut |item| {
            let minimum = match item.kind {
                OutlineKind::Line | OutlineKind::Choice => 2,
                _ => 1,
            };
            if item.last_line >= item.first_line + minimum {
                ranges.push(FoldingRange {
                    start_line: item.first_line - 1,
                    end_line: item.last_line - 1,
                    kind: Some(FoldingRangeKind::Region),
                    ..FoldingRange::default()
                });
            }
        });
    }
    ranges
}

/// `textDocument/documentSymbol`'s hierarchical answer. `lsp_types::DocumentSymbol` can only be
/// built by naming its deprecated `deprecated` field, which this server never sends.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct OutlineSymbol {
    name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    detail: Option<String>,
    kind: SymbolKind,
    range: Range,
    selection_range: Range,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    children: Vec<OutlineSymbol>,
}

/// Blocks, with their lines and choices beneath. Branches shape folding, not the outline, so
/// what a branch holds is listed under the block or choice around it.
pub(crate) fn document_symbols(text: &str, encoding: PositionEncoding) -> Vec<OutlineSymbol> {
    let lines = DocumentLines::new(text, encoding);
    let mut symbols = Vec::new();
    for item in &source_outline(text) {
        push_symbols(item, &lines, &mut symbols);
    }
    symbols
}

fn push_symbols(item: &OutlineItem, lines: &DocumentLines<'_>, into: &mut Vec<OutlineSymbol>) {
    let mut children = Vec::new();
    for child in &item.children {
        push_symbols(child, lines, &mut children);
    }
    let kind = match item.kind {
        OutlineKind::Block => SymbolKind::NAMESPACE,
        OutlineKind::Line => SymbolKind::STRING,
        OutlineKind::Choice => SymbolKind::ENUM_MEMBER,
        OutlineKind::If | OutlineKind::Else | OutlineKind::Match | OutlineKind::Case => {
            into.append(&mut children);
            return;
        }
    };
    let id = item.id.as_deref().map(|id| format!("@{id}"));
    let detail = match (item.speaker.as_deref(), id.as_deref()) {
        (Some(speaker), Some(id)) => Some(format!("{speaker} {id}")),
        (speaker, id) => speaker.or(id).map(ToOwned::to_owned),
    };
    // A line or choice still being written may have neither prose nor an ID yet.
    let name = if item.name.is_empty() {
        id.unwrap_or_else(|| fallback_name(item.kind).to_owned())
    } else {
        item.name.clone()
    };
    into.push(OutlineSymbol {
        name,
        detail,
        kind,
        range: lines.lines_range(item.first_line, item.last_line, false),
        selection_range: lines.lines_range(item.first_line, item.first_line, true),
        children,
    });
}

fn fallback_name(kind: OutlineKind) -> &'static str {
    match kind {
        OutlineKind::Choice => "choice",
        _ => "line",
    }
}

/// Block and stable ID declarations whose name contains `query`'s characters in order, ignoring
/// case, as editors' symbol search expects.
pub(crate) fn workspace_symbols<'a>(
    query: &str,
    snapshot: &AuthoringQuery<'_>,
    uri_for_key: impl Fn(&DocumentKey) -> Option<&'a Uri>,
    encoding: PositionEncoding,
) -> Vec<lsp_types::WorkspaceSymbol> {
    let (QueryResult::Ready(locations)
    | QueryResult::Partial {
        value: locations, ..
    }) = snapshot.project_symbols(SymbolQueryOptions::new(true))
    else {
        return Vec::new();
    };
    let query = query.to_lowercase();
    locations
        .iter()
        .filter(|location| location.role() == SymbolRole::Definition)
        .filter_map(|location| {
            let (name, kind) = declared_name(location)?;
            if !matches_in_order(&name.to_lowercase(), &query) {
                return None;
            }
            Some(lsp_types::WorkspaceSymbol {
                name,
                kind,
                tags: None,
                container_name: None,
                location: lsp_types::OneOf::Left(location_for_symbol(
                    location,
                    snapshot,
                    &uri_for_key,
                    encoding,
                )?),
                data: None,
            })
        })
        .collect()
}

fn declared_name(location: &SymbolLocation) -> Option<(String, SymbolKind)> {
    match (location.kind(), location.identity()) {
        (AuthoringKind::Block, SymbolIdentity::Block(block)) => {
            Some((block.as_str().to_owned(), SymbolKind::NAMESPACE))
        }
        (AuthoringKind::StableId, SymbolIdentity::Source(id)) => {
            Some((id.display_text()?, SymbolKind::KEY))
        }
        _ => None,
    }
}

fn matches_in_order(name: &str, query: &str) -> bool {
    let mut name = name.chars();
    query
        .chars()
        .all(|wanted| name.any(|found| found == wanted))
}

#[cfg(test)]
mod tests;
