use lsp_types::{CompletionItem, CompletionItemKind, CompletionResponse, Documentation, Position};
use recite_compiler::authoring::{
    AuthoringQuery, CompletionCandidate, CompletionCandidateDetail, CompletionCandidateKind,
    CompletionSiteKind, QueryResult, SchemaSummary,
};
use recite_core::{DocumentKey, SourceLineIndex, SourcePosition};
use recite_ui::{MsgId, UiCatalog};

use crate::position::{PositionEncoding, indexed_lsp_position_to_source};

/// Completion at `position`. `trigger` is the character the client typed to ask, if any.
pub(crate) fn completion(
    position: Position,
    trigger: Option<&str>,
    key: Option<&DocumentKey>,
    snapshot: &AuthoringQuery<'_>,
    schema: Option<&SchemaSummary>,
    catalog: &UiCatalog,
    encoding: PositionEncoding,
) -> Option<CompletionResponse> {
    let key = key?;
    let index = snapshot.document(key)?.source_index();
    let source_position = indexed_lsp_position_to_source(index, position, encoding)?;
    if !trigger_starts_a_target(index, source_position, trigger) {
        return None;
    }
    // Elsewhere, such as an effect line or a path, these characters are only punctuation.
    let opened = match trigger {
        Some("{") => Some(CompletionSiteKind::Input),
        Some("[" | "/") => Some(CompletionSiteKind::Markup),
        _ => None,
    };
    if let Some(opened) = opened
        && snapshot
            .completion_site(key, source_position)
            .is_none_or(|site| site.kind() != opened)
    {
        return None;
    }
    let result = snapshot.complete(key, source_position);
    let candidates = match result {
        QueryResult::Ready(candidates)
        | QueryResult::Partial {
            value: candidates, ..
        } => candidates,
        QueryResult::NoMatch | QueryResult::Unavailable(_) => return None,
        _ => return None,
    };
    let mut items = Vec::with_capacity(candidates.len());
    let block_detail = catalog.text(MsgId::LspCompletionBlock);
    for candidate in &candidates {
        snapshot.checkpoint().ok()?;
        if let Some(item) = completion_item(candidate, &block_detail, schema, catalog) {
            items.push(item);
        }
    }
    let unqualified_block_site =
        snapshot
            .completion_site(key, source_position)
            .is_some_and(|site| {
                site.kind() == CompletionSiteKind::Block && site.block_target().is_none()
            });
    if unqualified_block_site {
        extend_project_block_items(snapshot, &mut items, &block_detail)?;
    }
    items.sort_by(|left, right| left.label.cmp(&right.label));
    items.dedup_by(|left, right| left.label == right.label);
    Some(CompletionResponse::Array(items))
}

/// `:` and `>` ask for completion only where they end `::` (a `file.recite::block` target) or
/// `->` (a divert). Anywhere else, in prose or in `:if`, the character is punctuation and opens no
/// list.
fn trigger_starts_a_target(
    index: &SourceLineIndex,
    cursor: SourcePosition,
    trigger: Option<&str>,
) -> bool {
    let target = match trigger {
        Some(":") => "::",
        Some(">") => "->",
        Some("\"") => return false,
        _ => return true,
    };
    let line = usize::try_from(cursor.line().saturating_sub(1))
        .ok()
        .and_then(|line| index.line(line))
        .unwrap_or_default();
    let column = usize::try_from(cursor.column().saturating_sub(1)).unwrap_or(usize::MAX);
    let end = line
        .char_indices()
        .nth(column)
        .map_or(line.len(), |(offset, _)| offset);
    line[..end].ends_with(target)
}

fn extend_project_block_items(
    snapshot: &AuthoringQuery<'_>,
    items: &mut Vec<CompletionItem>,
    block_detail: &str,
) -> Option<()> {
    let result = snapshot.project_block_names();
    let names = match result {
        QueryResult::Ready(names) | QueryResult::Partial { value: names, .. } => names,
        QueryResult::NoMatch | QueryResult::Unavailable(_) | _ => return Some(()),
    };
    items.reserve(names.len());
    for name in names {
        snapshot.checkpoint().ok()?;
        items.push(CompletionItem {
            label: name.as_str().to_owned(),
            kind: Some(CompletionItemKind::REFERENCE),
            detail: Some(block_detail.to_owned()),
            ..CompletionItem::default()
        });
    }
    Some(())
}

fn completion_item(
    candidate: &CompletionCandidate,
    block_detail: &str,
    schema: Option<&SchemaSummary>,
    catalog: &UiCatalog,
) -> Option<CompletionItem> {
    let mut item = CompletionItem {
        label: candidate.name().to_owned(),
        kind: Some(candidate_kind(candidate.kind())),
        ..CompletionItem::default()
    };
    match candidate.kind() {
        CompletionCandidateKind::Block => {
            item.detail = Some(block_detail.to_owned());
        }
        CompletionCandidateKind::Speaker => {
            item.detail = Some(catalog.text(MsgId::LspCompletionSpeaker));
            if let CompletionCandidateDetail::Speaker { display_name } = candidate.detail() {
                item.documentation = display_name.clone().map(Documentation::String);
            }
        }
        CompletionCandidateKind::MetadataKey => {
            item.detail = Some(metadata_key_detail(candidate, catalog));
        }
        CompletionCandidateKind::MetadataValue => {
            if !recite_parser::is_metadata_symbol(candidate.name()) {
                return None;
            }
            item.detail = Some(metadata_value_detail(candidate, catalog));
        }
        CompletionCandidateKind::Condition => {
            // SchemaSummary retains the schema's ordered declaration maps.
            let conditions = schema?.conditions();
            let index = conditions
                .binary_search_by(|condition| condition.name().cmp(candidate.name()))
                .ok()?;
            let definition = &conditions[index];
            item.detail = Some(catalog.format_pairs(
                MsgId::LspCompletionCondition,
                [("returns", definition.returns().to_string())],
            ));
            item.documentation = Some(Documentation::String(
                catalog.text(MsgId::LspCompletionConditionDocumentation),
            ));
        }
        CompletionCandidateKind::Effect => {
            let effects = schema?.effects();
            let index = effects
                .binary_search_by(|effect| effect.name().cmp(candidate.name()))
                .ok()?;
            let definition = &effects[index];
            item.detail = Some(catalog.format_pairs(
                MsgId::LspCompletionEffect,
                [("modes", super::effect_detail(definition.modes()))],
            ));
            item.documentation = Some(Documentation::String(
                catalog.text(MsgId::LspCompletionEffectDocumentation),
            ));
        }
        CompletionCandidateKind::ArgumentName => {
            let CompletionCandidateDetail::Argument { type_ref, assigned } = candidate.detail()
            else {
                return None;
            };
            item.insert_text = (!assigned).then(|| format!("{}=", candidate.name()));
            item.detail = Some(type_ref.to_string());
        }
        CompletionCandidateKind::AvailabilityReason => {
            let CompletionCandidateDetail::AvailabilityReason {
                template,
                parameters,
            } = candidate.detail()
            else {
                return None;
            };
            // A reason with parameters is not authorable by the source syntax's
            // shorthand.  Keep the compiler's complete registry available to
            // other typed consumers while preserving the LSP contract.
            if *parameters != 0 {
                return None;
            }
            item.kind = Some(CompletionItemKind::CONSTANT);
            item.detail = Some(catalog.text(MsgId::LspCompletionAvailabilityReason));
            item.documentation = Some(Documentation::String(template.clone()));
        }
        CompletionCandidateKind::Input => {
            let CompletionCandidateDetail::Input(value_type) = candidate.detail() else {
                return None;
            };
            item.detail = Some(
                catalog.format_pairs(MsgId::LspCompletionInput, [("type", value_type.spelling())]),
            );
            item.documentation = Some(Documentation::String(
                catalog.text(MsgId::LspCompletionInputDocumentation),
            ));
        }
        CompletionCandidateKind::Markup => {
            item.detail = Some(catalog.text(MsgId::LspCompletionMarkup));
        }
        CompletionCandidateKind::ProjectionQuery
        | CompletionCandidateKind::ProjectionProjector
        | CompletionCandidateKind::ProjectionInput
        | CompletionCandidateKind::ProjectionQueryResult
        | CompletionCandidateKind::ProjectionOutput
        | CompletionCandidateKind::ProjectionLabel => {
            // Projection names are only completed in the schema manifest.  A
            // source query should not leak schema-only lexical candidates.
            return None;
        }
        _ => return None,
    }
    Some(item)
}

fn candidate_kind(kind: CompletionCandidateKind) -> CompletionItemKind {
    match kind {
        CompletionCandidateKind::Block | CompletionCandidateKind::ProjectionProjector => {
            CompletionItemKind::REFERENCE
        }
        CompletionCandidateKind::Speaker | CompletionCandidateKind::AvailabilityReason => {
            CompletionItemKind::CONSTANT
        }
        CompletionCandidateKind::MetadataKey | CompletionCandidateKind::ArgumentName => {
            CompletionItemKind::FIELD
        }
        CompletionCandidateKind::MetadataValue | CompletionCandidateKind::ProjectionOutput => {
            CompletionItemKind::VALUE
        }
        CompletionCandidateKind::Condition
        | CompletionCandidateKind::Effect
        | CompletionCandidateKind::ProjectionQuery => CompletionItemKind::FUNCTION,
        CompletionCandidateKind::ProjectionInput
        | CompletionCandidateKind::ProjectionQueryResult
        | CompletionCandidateKind::Input => CompletionItemKind::VARIABLE,
        CompletionCandidateKind::ProjectionLabel => CompletionItemKind::CONSTANT,
        _ => CompletionItemKind::VALUE,
    }
}

fn metadata_key_detail(candidate: &CompletionCandidate, catalog: &UiCatalog) -> String {
    match candidate.detail() {
        CompletionCandidateDetail::Metadata { domain, .. } => domain.as_deref().map_or_else(
            || catalog.text(MsgId::LspCompletionMetadataKey),
            |domain| {
                catalog.format_pairs(
                    MsgId::LspCompletionMetadataKeyWithDomain,
                    [("domain", domain)],
                )
            },
        ),
        _ => catalog.text(MsgId::LspCompletionMetadataKey),
    }
}

fn metadata_value_detail(candidate: &CompletionCandidate, catalog: &UiCatalog) -> String {
    match candidate.detail() {
        CompletionCandidateDetail::Speaker { .. } => catalog.text(MsgId::LspCompletionSpeaker),
        CompletionCandidateDetail::Metadata { domain, .. } => domain.as_deref().map_or_else(
            || catalog.text(MsgId::LspCompletionMetadataKey),
            |domain| catalog.format_pairs(MsgId::LspCompletionMetadataDomain, [("domain", domain)]),
        ),
        CompletionCandidateDetail::SchemaType(type_ref) => type_ref.to_string(),
        _ => catalog.text(MsgId::LspCompletionMetadataKey),
    }
}

#[cfg(test)]
mod tests;
