//! Move a running session onto a rebuilt revision of its asset.

use recite_core::compiled::DialogueRef;

use crate::DialogueSession;
use crate::session::SessionPhase;
use crate::session_snapshot::{DialogueSessionSnapshotError, SnapshotCache, snapshot_with};
use crate::traversal::AssetView;

use super::landmarks::ResumeCache;
use super::outcome::{PromptResume, ResumeLevel, ResumeOptions, ResumeReport, SessionResume};
use super::relocate::{ensure_same_asset_id, resume_in};

/// Moves `session`, running against `current`, onto `rebuilt`, by the rules of
/// [`resume_session`](super::resume_session).
///
/// `session` is left as it was, so it can keep playing `current` when the result is a
/// [`ResumeFallback`](super::ResumeFallback), whose effects then still belong to it. A waiting prompt is presented again on the next
/// advance. A pending blocking effect is not emitted again, because the game is already carrying it
/// out.
pub fn reload_session<'current, 'rebuilt>(
    current: impl Into<DialogueRef<'current>>,
    session: &DialogueSession,
    rebuilt: impl Into<DialogueRef<'rebuilt>>,
    options: &ResumeOptions,
) -> Result<SessionResume, DialogueSessionSnapshotError> {
    let current = current.into();
    let view = AssetView::new(rebuilt)?;
    let rebuilt = view.dialogue();
    ensure_same_asset_id(current.header(), view.header())?;
    if rebuilt.content_fingerprint().ok() == Some(&session.compiled_payload_fingerprint) {
        return unmoved(current, session);
    }
    // Only an exact restore reads the saved sources, and the revisions differ.
    let snapshot = snapshot_with(
        current,
        session,
        Some(Vec::new()),
        &mut SnapshotCache::default(),
    )?;
    let mut resumed = resume_in(view, &snapshot, options, &mut ResumeCache::default())?;
    if let SessionResume::Resumed { session: moved, .. } = &mut resumed
        && let (SessionPhase::AwaitingEffect(moved), SessionPhase::AwaitingEffect(effect)) =
            (&mut moved.phase, &session.phase)
    {
        moved.reemit_on_next = effect.reemit_on_next;
    }
    Ok(resumed)
}

fn unmoved(
    asset: DialogueRef<'_>,
    session: &DialogueSession,
) -> Result<SessionResume, DialogueSessionSnapshotError> {
    let view = AssetView::new(asset)?;
    view.ensure_session_matches(session)?;
    let mut session = session.clone();
    let prompt = match &mut session.phase {
        SessionPhase::AwaitingChoice(prompt) => {
            prompt.reemit_on_next = true;
            PromptResume::Kept
        }
        _ => PromptResume::None,
    };
    let report = ResumeReport {
        level: ResumeLevel::Exact,
        block_id: recite_core::BlockId::new(view.block_at(session.current_block)?.id)
            .map_err(crate::DialogueError::from)?,
        prompt,
        schema_changed: false,
        compiler_changed: false,
    };
    Ok(SessionResume::Resumed { session, report })
}
