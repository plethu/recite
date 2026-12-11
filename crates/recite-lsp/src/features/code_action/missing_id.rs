use recite_compiler::authoring::{AuthoringQuery, SourceRange};
use recite_core::StableIdGenerator;

use super::CodeActionDocument;
use crate::edit_projection::{EditDocument, project_plan};

pub(super) fn edit(
    document: &CodeActionDocument<'_>,
    snapshot: &AuthoringQuery<'_>,
    documents: &[EditDocument<'_>],
    range: SourceRange,
) -> Option<lsp_types::WorkspaceEdit> {
    let plan = snapshot
        .plan_insert_missing_ids_in_range(document.source.key, range, &mut fresh_ids())
        .ok()?;
    (plan.edits().len() == 1).then(|| project_plan(&plan, snapshot, documents))?
}

pub(super) fn fix_all(
    document: &CodeActionDocument<'_>,
    snapshot: &AuthoringQuery<'_>,
    documents: &[EditDocument<'_>],
) -> Option<lsp_types::WorkspaceEdit> {
    let plan = snapshot
        .plan_insert_missing_ids_for_document(document.source.key, &mut fresh_ids())
        .ok()?;
    project_plan(&plan, snapshot, documents)
}

/// The missing-ID actions write new author-visible IDs.
#[allow(
    clippy::disallowed_methods,
    reason = "fresh IDs are random so branches inserting at the same place do not collide"
)]
fn fresh_ids() -> StableIdGenerator {
    StableIdGenerator::from_system()
}
