use recite_core::compiled::{BlockIndex, DialogueRef, StatementIndex};

use crate::DialogueSession;
use crate::session::SessionPhase;
use crate::session_snapshot::{
    CURRENT_SESSION_SNAPSHOT_FORMAT_VERSION, DialogueSessionSnapshot, DialogueSessionSnapshotError,
    SessionSnapshotRef, SnapshotCache, resume_anchor_snapshot, statement_range,
};
use crate::traversal::AssetView;

use super::identity::ensure_snapshot_matches_asset;
use super::pending_effect::restore_pending_effect;
use super::prompt::restore_pending_prompt;
use super::references::{
    invalid_snapshot, restore_choice_ids, restore_effects, restore_locale, snapshot_reference,
};
use super::stack::{restore_frames, validate_range_stack, validate_statement_pointer};

/// Restores a session against the exact asset it was saved against.
///
/// Any change to the compiled payload is rejected. Use
/// [`crate::resume::resume_session`] to resume against a patched asset.
pub fn restore_session<'a>(
    asset: impl Into<DialogueRef<'a>>,
    snapshot: &DialogueSessionSnapshot,
) -> Result<DialogueSession, DialogueSessionSnapshotError> {
    restore_with(asset.into(), snapshot, &mut SnapshotCache::default())
}

/// [`restore_session`], taking what it derives from `asset` from `cache`.
pub(crate) fn restore_with(
    asset: DialogueRef<'_>,
    snapshot: &DialogueSessionSnapshot,
    cache: &mut SnapshotCache,
) -> Result<DialogueSession, DialogueSessionSnapshotError> {
    if snapshot.snapshot_format_version != CURRENT_SESSION_SNAPSHOT_FORMAT_VERSION {
        return Err(DialogueSessionSnapshotError::UnsupportedFormat {
            snapshot_format_version: snapshot.snapshot_format_version,
        });
    }

    let asset_view = AssetView::new(asset)?;
    let compiled_payload_fingerprint = ensure_snapshot_matches_asset(asset, snapshot)?;

    let current_block = BlockIndex::new(snapshot.current_block);
    let block = snapshot_reference("current block", asset_view.block_at(current_block))?;

    let current_range = statement_range(snapshot.current_range);
    snapshot_reference("current range", asset_view.statement_range(current_range))?;

    let next_statement = StatementIndex::new(snapshot.next_statement);
    validate_statement_pointer("next statement", current_range, next_statement)?;

    let continuation_stack = restore_frames(asset_view, &snapshot.continuation_stack)?;
    validate_range_stack(
        asset_view,
        block.statements,
        current_range,
        &continuation_stack,
    )?;
    let previous_prompt_choices = restore_choice_ids(&snapshot.previous_prompt_choices)?;
    let selected_choice_history = restore_choice_ids(&snapshot.selected_choice_history)?;
    let mut deferred_effects = restore_effects(&snapshot.deferred_effects)?;
    // Restored histories stay shared until an append; retain only their rows.
    deferred_effects.shrink_to_fit();
    let locale = restore_locale(snapshot.locale.as_deref())?;
    let pending_prompt = restore_pending_prompt(
        asset_view,
        snapshot.pending_prompt.as_ref(),
        &previous_prompt_choices,
        snapshot.ended,
        current_range,
        next_statement,
    )?;
    let pending_effect = restore_pending_effect(
        asset_view,
        snapshot.pending_effect.as_ref(),
        pending_prompt.is_some(),
        snapshot.ended,
        current_range,
        next_statement,
        snapshot.trace_counter,
    )?;
    let phase = match (pending_prompt, pending_effect, snapshot.ended) {
        (None, None, false) => SessionPhase::Running,
        (Some(prompt), None, false) => SessionPhase::AwaitingChoice(prompt),
        (None, Some(effect), false) => SessionPhase::AwaitingEffect(effect),
        (None, None, true) => SessionPhase::Ended,
        _ => return Err(invalid_snapshot("session phase fields conflict")),
    };

    let header = asset
        .header()
        .to_owned_header()
        .map_err(crate::DialogueError::from)?;
    let session = DialogueSession {
        asset_id: header.asset_id,
        format_version: header.format_version,
        compiler_compatibility_version: header.compiler_compatibility_version,
        compiler_version: header.compiler_version,
        source_map_id: header.source_map_id,
        schema_fingerprint: header.schema_fingerprint,
        compiled_payload_fingerprint,
        source_digest: asset.source_digest(),
        current_block,
        current_range,
        next_statement,
        continuation_stack,
        phase,
        previous_prompt_choices,
        selected_choice_history,
        deferred_effects: deferred_effects.into(),
        locale,
        trace_counter: snapshot.trace_counter,
    };
    ensure_resume_fields_match(asset, &session, snapshot, cache)?;
    Ok(session)
}

/// The revision-independent fields are derived data. On the exact asset they
/// must equal what this session would save, or a later patched restore could
/// relocate to a different position than the one restored here.
fn ensure_resume_fields_match(
    asset: DialogueRef<'_>,
    session: &DialogueSession,
    snapshot: &DialogueSessionSnapshot,
    cache: &mut SnapshotCache,
) -> Result<(), DialogueSessionSnapshotError> {
    let expected = SessionSnapshotRef::with_cache(asset, session, cache)?;
    if snapshot.block_id != expected.block_id() {
        return Err(invalid_snapshot(
            "saved block id does not match the current block",
        ));
    }
    if snapshot.block_digests != expected.block_digests() {
        return Err(invalid_snapshot(
            "saved block digests do not match the current block",
        ));
    }
    if snapshot.resume_anchor != resume_anchor_snapshot(expected.resume_anchor())? {
        return Err(invalid_snapshot(
            "saved resume anchor does not match the saved position",
        ));
    }
    Ok(())
}
