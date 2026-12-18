//! Quick fix for dialogue typed on a header: the kernel moves it into the statement's body.
use lsp_types::{CodeAction, CodeActionKind, CodeActionOrCommand, CodeActionParams};
use recite_compiler::authoring::{AuthoringQuery, SourceRange};
use recite_core::Indent;
use recite_ui::{MsgId, UiCatalog};

use super::CodeActionDocument;
use crate::edit_projection::{EditDocument, project_plan};

pub(super) fn actions(
    params: &CodeActionParams,
    range: SourceRange,
    document: &CodeActionDocument<'_>,
    indent: Indent,
    snapshot: &AuthoringQuery<'_>,
    documents: &[EditDocument<'_>],
    catalog: &UiCatalog,
) -> Vec<CodeActionOrCommand> {
    let Ok(plan) = snapshot.plan_move_header_prose_in_range(document.source.key, range, indent)
    else {
        return Vec::new();
    };
    let Some(edit) = project_plan(&plan, snapshot, documents) else {
        return Vec::new();
    };
    vec![CodeActionOrCommand::CodeAction(CodeAction {
        title: catalog.text(MsgId::LspCodeActionMoveHeaderProse),
        kind: Some(CodeActionKind::QUICKFIX),
        diagnostics: Some(params.context.diagnostics.clone()),
        edit: Some(edit),
        is_preferred: Some(true),
        ..CodeAction::default()
    })]
}
