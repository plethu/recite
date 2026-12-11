use lsp_types::{CodeAction, CodeActionKind, CodeActionOrCommand, CodeActionParams};
use recite_compiler::authoring::{AuthoringEditOperation, AuthoringQuery, SourceRange};
use recite_ui::{MsgId, UiCatalog};

use super::CodeActionDocument;
use crate::edit_projection::{EditDocument, project_plan};

pub(super) fn actions(
    params: &CodeActionParams,
    range: SourceRange,
    document: &CodeActionDocument<'_>,
    snapshot: &AuthoringQuery<'_>,
    documents: &[EditDocument<'_>],
    catalog: &UiCatalog,
) -> Vec<CodeActionOrCommand> {
    let Ok(plan) = snapshot.plan_create_block_stub_in_range(document.source.key, range) else {
        return Vec::new();
    };
    let AuthoringEditOperation::CreateBlockStub { block, .. } = plan.operation() else {
        return Vec::new();
    };
    let Some(edit) = project_plan(&plan, snapshot, documents) else {
        return Vec::new();
    };
    vec![CodeActionOrCommand::CodeAction(CodeAction {
        title: catalog.format_pairs(
            MsgId::LspCodeActionCreateBlockStub,
            [("block", block.as_str())],
        ),
        kind: Some(CodeActionKind::QUICKFIX),
        diagnostics: Some(params.context.diagnostics.clone()),
        edit: Some(edit),
        ..CodeAction::default()
    })]
}
