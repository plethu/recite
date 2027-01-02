use recite_core::{
    ChoiceId,
    compiled::{StatementIndex, StatementRange, views::StatementKindView},
};

use crate::session::{PendingPrompt, PendingPromptChoice};
use crate::session_snapshot::{
    DialogueSessionPendingPromptSnapshot, DialogueSessionSnapshotError, availability_from_snapshot,
};
use crate::traversal::AssetView;

use super::pending_position::validate_pending_statement_position;
use super::references::{
    choice_id, invalid_snapshot, invalid_snapshot_with_source, snapshot_reference,
};

pub(super) fn restore_pending_prompt(
    asset: AssetView<'_>,
    snapshot: Option<&DialogueSessionPendingPromptSnapshot>,
    previous_prompt_choices: &[ChoiceId],
    ended: bool,
    current_range: StatementRange,
    next_statement: StatementIndex,
) -> Result<Option<PendingPrompt>, DialogueSessionSnapshotError> {
    let Some(snapshot) = snapshot else {
        return Ok(None);
    };
    if ended {
        return Err(invalid_snapshot(
            "ended sessions cannot have a pending prompt",
        ));
    }
    if snapshot.choices.is_empty() {
        return Err(invalid_snapshot("pending prompt has no choices"));
    }

    let statement_index = StatementIndex::new(snapshot.statement);
    validate_pending_statement_position("prompt", statement_index, current_range, next_statement)?;
    let statement = snapshot_reference(
        "pending prompt statement",
        asset.statement_at(statement_index),
    )?;
    let StatementKindView::Prompt { choices, .. } = &statement.kind else {
        return Err(invalid_snapshot(format!(
            "pending prompt statement {} is not a prompt",
            statement_index.as_u32()
        )));
    };
    let compiled_choices = asset.choices(*choices)?;
    if compiled_choices.len() != snapshot.choices.len() {
        return Err(invalid_snapshot(format!(
            "pending prompt choice count {} does not match compiled prompt choice count {}",
            snapshot.choices.len(),
            compiled_choices.len()
        )));
    }

    let mut pending_choices = Vec::with_capacity(snapshot.choices.len());
    for (compiled_choice, snapshot_choice) in compiled_choices.iter().zip(&snapshot.choices) {
        let compiled_choice = compiled_choice.map_err(crate::DialogueError::from)?;
        let choice_id = choice_id(&snapshot_choice.id)?;
        if compiled_choice.id != choice_id.as_str() {
            return Err(invalid_snapshot(format!(
                "pending prompt choice `{}` does not match compiled choice `{}`",
                snapshot_choice.id, compiled_choice.id
            )));
        }
        let availability = availability_from_snapshot(snapshot_choice.availability.clone())
            .map_err(invalid_snapshot_with_source)?;
        pending_choices.push(PendingPromptChoice {
            id: choice_id,
            target: compiled_choice.target,
            availability,
        });
    }

    if pending_choices
        .iter()
        .map(|choice| &choice.id)
        .ne(previous_prompt_choices)
    {
        return Err(invalid_snapshot(
            "pending prompt choices must match previous prompt choices",
        ));
    }

    Ok(Some(PendingPrompt {
        statement: statement_index,
        choices: pending_choices,
        reemit_on_next: true,
    }))
}
