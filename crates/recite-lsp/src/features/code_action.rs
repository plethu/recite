mod block_stub;
mod header_prose;
mod missing_id;
pub(crate) mod schema_capability;
mod schema_entry;
mod suggestion;
#[cfg(test)]
mod tests;

use lsp_types::{
    CodeAction, CodeActionKind, CodeActionOrCommand, CodeActionParams, CodeActionResponse,
    DocumentChanges, OneOf, OptionalVersionedTextDocumentIdentifier, Position, Range,
    TextDocumentEdit, TextEdit, Uri, WorkspaceEdit,
};
use recite_compiler::authoring::{AuthoringQuery, SourceRange};
use recite_core::schema::{SchemaSource, SchemaSourceEditPlan};
use recite_core::{Indent, SourcePosition};
use recite_ui::{MsgId, UiCatalog};

use crate::edit_projection::EditDocument;
use crate::position::{PositionEncoding, indexed_lsp_position_to_source, whole_text_range};
use crate::summary::FileSummary;

pub(crate) struct CodeActionDocument<'a> {
    pub(crate) source: EditDocument<'a>,
    pub(crate) summary: &'a FileSummary,
}

pub(crate) struct SchemaCodeActionDocument {
    pub(crate) uri: Uri,
    pub(crate) text: String,
    pub(crate) encoding: PositionEncoding,
    pub(crate) summary: recite_compiler::authoring::SchemaSummary,
    pub(crate) source: SchemaSource,
    pub(crate) version: i32,
}

pub(crate) fn code_action(
    params: &CodeActionParams,
    snapshot: &AuthoringQuery<'_>,
    documents: &[CodeActionDocument<'_>],
    schema: Option<SchemaCodeActionDocument>,
    schema_summary: Option<&recite_compiler::authoring::SchemaSummary>,
    // Reads the requested document's project indent, or `None` when its manifest can't be read.
    // Called only when a quick fix needs it, so most requests touch no files.
    indent: &dyn Fn() -> Option<Indent>,
    catalog: &UiCatalog,
) -> Option<CodeActionResponse> {
    let document = documents
        .iter()
        .find(|document| *document.source.uri == params.text_document.uri)?;
    let edit_documents = documents
        .iter()
        .map(|document| document.source)
        .collect::<Vec<_>>();

    let mut actions = Vec::new();
    let include_quick_fix = includes_kind(params, &CodeActionKind::QUICKFIX);
    let include_fix_all = includes_kind(params, &CodeActionKind::SOURCE_FIX_ALL);
    // The one place this request's protocol range becomes a source range.
    let range = source_range(snapshot, &document.source, params.range);

    if includes_kind(params, &CodeActionKind::REFACTOR)
        && let Some(schema_summary) = schema_summary
    {
        actions.extend(schema_capability::actions_at(
            schema_summary,
            schema.is_some(),
            catalog,
            range
                .and_then(|range| identifier_at(document.source.text, range.start()))
                .as_deref(),
        ));
    }

    let quick_fix_edit = match range {
        Some(range) if include_quick_fix => {
            missing_id::edit(document, snapshot, &edit_documents, range)
        }
        _ => None,
    };
    if let Some(edit) = quick_fix_edit {
        actions.push(CodeActionOrCommand::CodeAction(CodeAction {
            title: catalog.text(MsgId::LspCodeActionInsertMissingId),
            kind: Some(CodeActionKind::QUICKFIX),
            diagnostics: Some(params.context.diagnostics.clone()),
            edit: Some(edit),
            ..CodeAction::default()
        }));
    }
    if include_quick_fix && let Some(range) = range {
        if snapshot.has_header_prose_in_range(document.source.key, range)
            && let Some(indent) = indent()
        {
            actions.extend(header_prose::actions(
                params,
                range,
                document,
                indent,
                snapshot,
                &edit_documents,
                catalog,
            ));
        }
        actions.extend(suggestion::actions(
            params,
            range,
            document,
            snapshot,
            &edit_documents,
            catalog,
        ));
        actions.extend(block_stub::actions(
            params,
            range,
            document,
            snapshot,
            &edit_documents,
            catalog,
        ));
        if let Some(schema) = schema {
            actions.extend(schema_entry::actions(
                params, range, document, documents, &schema, catalog,
            ));
        }
    }

    let fix_all_edit = if include_fix_all {
        missing_id::fix_all(document, snapshot, &edit_documents)
    } else {
        None
    };
    if let Some(edit) = fix_all_edit {
        actions.push(CodeActionOrCommand::CodeAction(CodeAction {
            title: catalog.text(MsgId::LspCodeActionInsertAllMissingIds),
            kind: Some(CodeActionKind::SOURCE_FIX_ALL),
            edit: Some(edit),
            ..CodeAction::default()
        }));
    }

    Some(actions)
}

pub(crate) fn includes_quick_fix(params: &CodeActionParams) -> bool {
    includes_kind(params, &CodeActionKind::QUICKFIX)
}

fn source_range(
    snapshot: &AuthoringQuery<'_>,
    document: &EditDocument<'_>,
    range: Range,
) -> Option<SourceRange> {
    let index = snapshot.document(document.key)?.source_index();
    let start = indexed_lsp_position_to_source(index, range.start, document.encoding)?;
    let end = indexed_lsp_position_to_source(index, range.end, document.encoding)?;
    Some(SourceRange::new(start, end))
}

/// The schema-style identifier (letters, digits, `_`, `-`, `.`) touching a source position.
fn identifier_at(text: &str, position: SourcePosition) -> Option<String> {
    let line_index = usize::try_from(position.line().checked_sub(1)?).ok()?;
    let (line, _) = recite_core::source_lines(text).nth(line_index)?;
    let column = usize::try_from(position.column().checked_sub(1)?).ok()?;
    let cursor = line
        .char_indices()
        .nth(column)
        .map_or(line.len(), |(index, _)| index);
    let is_part = |character: char| character.is_alphanumeric() || "_-.".contains(character);
    let start = line[..cursor]
        .char_indices()
        .rev()
        .take_while(|(_, character)| is_part(*character))
        .last()
        .map_or(cursor, |(index, _)| index);
    let end = line[cursor..]
        .char_indices()
        .find(|(_, character)| !is_part(*character))
        .map_or(line.len(), |(index, _)| cursor + index);
    (start < end).then(|| line[start..end].to_owned())
}

fn includes_kind(params: &CodeActionParams, kind: &CodeActionKind) -> bool {
    params
        .context
        .only
        .as_ref()
        .is_none_or(|kinds| kinds.iter().any(|candidate| candidate == kind))
}

pub(crate) fn schema_workspace_edit(
    schema: &SchemaCodeActionDocument,
    plan: &SchemaSourceEditPlan,
    documents: &[CodeActionDocument<'_>],
) -> Option<WorkspaceEdit> {
    let mut source = schema.source.clone();
    plan.apply(&mut source).ok()?;
    if source.source_text() != plan.replacement_text()
        || schema.source.source_text() != schema.text
        || schema.source.source_text_fingerprint() != *plan.expected_text_fingerprint()
        || schema.source.source_fingerprint() != plan.expected_source_fingerprint()
    {
        return None;
    }

    let mut changes = vec![TextDocumentEdit {
        text_document: OptionalVersionedTextDocumentIdentifier {
            uri: schema.uri.clone(),
            version: Some(schema.version),
        },
        edits: vec![OneOf::Left(TextEdit {
            range: whole_text_range(&schema.text, schema.encoding),
            new_text: plan.replacement_text(),
        })],
    }];
    changes.extend(
        documents
            .iter()
            .filter(|document| {
                document.source.layer == recite_compiler::authoring::DocumentLayer::Open
            })
            .map(|document| TextDocumentEdit {
                text_document: OptionalVersionedTextDocumentIdentifier {
                    uri: document.source.uri.clone(),
                    version: document
                        .source
                        .version
                        .and_then(|version| i32::try_from(version.as_i64()).ok()),
                },
                edits: Vec::new(),
            }),
    );
    changes.sort_by(|left, right| {
        left.text_document
            .uri
            .as_str()
            .cmp(right.text_document.uri.as_str())
    });
    if changes
        .windows(2)
        .any(|pair| pair[0].text_document.uri == pair[1].text_document.uri)
    {
        return None;
    }
    Some(WorkspaceEdit {
        changes: None,
        document_changes: Some(DocumentChanges::Edits(changes)),
        change_annotations: None,
    })
}

pub(crate) fn ranges_intersect(left: Range, right: Range) -> bool {
    position_le(left.start, right.end) && position_le(right.start, left.end)
}

fn position_le(left: Position, right: Position) -> bool {
    left.line < right.line || (left.line == right.line && left.character <= right.character)
}
