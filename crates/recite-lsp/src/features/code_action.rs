mod block_stub;
mod header_prose;
mod missing_id;
pub(crate) mod schema_capability;
mod schema_entry;
mod suggestion;

use lsp_types::{
    CodeAction, CodeActionKind, CodeActionOrCommand, CodeActionParams, CodeActionResponse,
    DocumentChanges, OneOf, OptionalVersionedTextDocumentIdentifier, Position, Range,
    TextDocumentEdit, TextEdit, Uri, WorkspaceEdit,
};
use recite_compiler::authoring::AuthoringQuery;
use recite_core::schema::{SchemaSource, SchemaSourceEditPlan};
use recite_ui::{MsgId, UiCatalog};

use crate::edit_projection::EditDocument;
use crate::summary::FileSummary;

pub(crate) struct CodeActionDocument<'a> {
    pub(crate) source: EditDocument<'a>,
    pub(crate) summary: &'a FileSummary,
}

pub(crate) struct SchemaCodeActionDocument {
    pub(crate) uri: Uri,
    pub(crate) text: String,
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

    if includes_kind(params, &CodeActionKind::REFACTOR)
        && let Some(schema_summary) = schema_summary
    {
        actions.extend(schema_capability::actions_at(
            schema_summary,
            schema.is_some(),
            catalog,
            identifier_at(document.source.text, params.range.start).as_deref(),
        ));
    }

    let quick_fix_edit = if include_quick_fix {
        missing_id::edit(document, snapshot, &edit_documents, params.range)
    } else {
        None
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
    if include_quick_fix {
        actions.extend(header_prose::actions(
            params,
            document,
            snapshot,
            &edit_documents,
            catalog,
        ));
        actions.extend(suggestion::actions(
            params,
            document,
            snapshot,
            &edit_documents,
            catalog,
        ));
        actions.extend(block_stub::actions(
            params,
            document,
            snapshot,
            &edit_documents,
            catalog,
        ));
        if let Some(schema) = schema {
            actions.extend(schema_entry::actions(
                params, document, documents, &schema, catalog,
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

/// The schema-style identifier (letters, digits, `_`, `-`, `.`) touching an LSP position.
fn identifier_at(text: &str, position: Position) -> Option<String> {
    let (line, _) = recite_core::source_lines(text).nth(usize::try_from(position.line).ok()?)?;
    let mut units = 0usize;
    let mut cursor = line.len();
    for (index, character) in line.char_indices() {
        if units >= position.character as usize {
            cursor = index;
            break;
        }
        units += character.len_utf16();
    }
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
            range: full_document_range(&schema.text),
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

fn full_document_range(text: &str) -> Range {
    let (line, (content, _)) = recite_core::source_lines(text)
        .enumerate()
        .last()
        .unwrap_or((0, ("", "")));
    let character = content.encode_utf16().count();
    Range {
        start: Position::new(0, 0),
        // LSP positions are u32; a longer document ends at the furthest one it can name.
        end: Position::new(
            u32::try_from(line).unwrap_or(u32::MAX),
            u32::try_from(character).unwrap_or(u32::MAX),
        ),
    }
}

pub(crate) fn ranges_intersect(left: Range, right: Range) -> bool {
    position_le(left.start, right.end) && position_le(right.start, left.end)
}

fn position_le(left: Position, right: Position) -> bool {
    left.line < right.line || (left.line == right.line && left.character <= right.character)
}
