use lsp_types::Range;
use recite_compiler::authoring::{
    AuthoringEditError, AuthoringEditPlan, AuthoringQuery, SourceRange,
};
use recite_core::StableIdGenerator;

use super::CodeActionDocument;
use crate::edit_projection::{EditDocument, project_plan};
use crate::position::indexed_lsp_position_to_source;

pub(super) fn edit(
    document: &CodeActionDocument<'_>,
    snapshot: &AuthoringQuery<'_>,
    documents: &[EditDocument<'_>],
    range: Range,
) -> Option<lsp_types::WorkspaceEdit> {
    let plan = plan_for_range(snapshot, document, range)?;
    (plan.edits().len() == 1).then(|| project_plan(&plan, snapshot, documents))?
}

fn plan_for_range(
    snapshot: &AuthoringQuery<'_>,
    document: &CodeActionDocument<'_>,
    range: Range,
) -> Option<AuthoringEditPlan> {
    let start = indexed_lsp_position_to_source(
        snapshot.document(document.source.key)?.source_index(),
        range.start,
    )?;
    let end = indexed_lsp_position_to_source(
        snapshot.document(document.source.key)?.source_index(),
        range.end,
    )?;
    let source_range = SourceRange::new(start, end);
    match snapshot.plan_insert_missing_ids_in_range(
        document.source.key,
        source_range,
        &mut fresh_ids(),
    ) {
        Ok(plan) => Some(plan),
        Err(AuthoringEditError::NoEdits | AuthoringEditError::NoSymbol { .. }) => None,
        Err(_) => None,
    }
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
    reason = "fresh authored IDs are drawn at random by contract (spec §5.4.2)"
)]
fn fresh_ids() -> StableIdGenerator {
    StableIdGenerator::from_system()
}
