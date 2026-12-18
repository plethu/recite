//! Find a saved position again in a patched asset.

use recite_core::compiled::{
    CompiledBlock, CompiledMatchPattern, CompiledStatementKind, StatementIndex, StatementRange,
};

use crate::anchor::{StatementKey, statement_key, statement_landmark};
use crate::session::{
    PendingEffect, PendingPrompt, PendingPromptChoice, SessionPhase, StatementFrame,
};
use crate::session_serialization::references::{invalid_snapshot, invalid_snapshot_with_source};
use crate::session_snapshot::{
    DialogueBranchSnapshot, DialogueEffectModeSnapshot, DialogueLandmarkSnapshot,
    DialoguePositionAnchorSnapshot, DialogueSessionSnapshot, DialogueSessionSnapshotError,
    DialogueStatementSignatureSnapshot, availability_from_snapshot, effect_request_from_snapshot,
};
use crate::traversal::{AssetView, dialogue_effect_request};

use super::landmarks::LandmarkSearch;
use super::matching::{landmark_changed_kind, landmark_matches, signature_matches};
use super::outcome::{PromptResume, ResumeFallbackReason};
use super::relocate::landmark_from_snapshot;

pub(super) struct LocatedPosition {
    pub(super) frames: Vec<StatementFrame>,
    pub(super) current_range: StatementRange,
    pub(super) next_statement: StatementIndex,
    pub(super) phase: SessionPhase,
    pub(super) prompt: PromptResume,
}

/// Relocates the saved position. The outer error is a hard failure; the
/// inner one is a structured fallback reason.
pub(super) fn locate_session(
    view: AssetView<'_>,
    block: &CompiledBlock,
    snapshot: &DialogueSessionSnapshot,
    structure_unchanged: bool,
    search: &mut LandmarkSearch,
) -> Result<Result<LocatedPosition, ResumeFallbackReason>, DialogueSessionSnapshotError> {
    if snapshot.ended {
        let range = block.statements;
        return Ok(Ok(LocatedPosition {
            frames: Vec::new(),
            current_range: range,
            next_statement: range_end(range)?,
            phase: SessionPhase::Ended,
            prompt: PromptResume::None,
        }));
    }

    let anchor = &snapshot.resume_anchor;
    let mut range = block.statements;
    let mut frames = Vec::with_capacity(anchor.frames.len());
    // The nearest line or prompt before the current range, which names a
    // change in a branch that has no line of its own before the saved point.
    let mut enclosing = None;
    for frame in &anchor.frames {
        if frame.position.trail.is_empty() {
            return Err(invalid_snapshot(
                "a resume frame must end at the branching statement it entered",
            ));
        }
        let next = match locate(view, range, &frame.position, search)? {
            Ok(next) => next,
            Err(reason) => return Ok(Err(name_enclosing(reason, enclosing)?)),
        };
        enclosing = frame.position.landmark.as_ref().or(enclosing);
        let Some(child) = select_branch(view, previous(next)?, &frame.branch)? else {
            return Ok(Err(ResumeFallbackReason::BranchRemoved));
        };
        frames.push(StatementFrame {
            range,
            next_statement: next,
        });
        range = child;
    }
    let next = match locate(view, range, &anchor.position, search)? {
        Ok(next) => next,
        Err(reason) => return Ok(Err(name_enclosing(reason, enclosing)?)),
    };

    let (next_statement, phase, prompt) = if let Some(pending) = &snapshot.pending_prompt {
        let position = &anchor.position;
        if !matches!(
            position.landmark,
            Some(DialogueLandmarkSnapshot::Prompt { .. })
        ) || !position.trail.is_empty()
        {
            return Err(invalid_snapshot(
                "a pending prompt must be the landmark of the saved position",
            ));
        }
        if pending
            .choices
            .iter()
            .map(|choice| choice.id.as_str())
            .ne(snapshot.previous_prompt_choices.iter().map(String::as_str))
        {
            return Err(invalid_snapshot(
                "pending prompt choices must match previous prompt choices",
            ));
        }
        let statement = previous(next)?;
        let CompiledStatementKind::Prompt { choices, .. } = &view.statement_at(statement)?.kind
        else {
            return Err(invalid_snapshot("relocated pending prompt is not a prompt"));
        };
        if pending.choices.is_empty() {
            return Err(invalid_snapshot("pending prompt has no choices"));
        }
        // Saved availability must parse whether or not it is kept.
        let availability = pending
            .choices
            .iter()
            .map(|choice| {
                availability_from_snapshot(choice.availability.clone())
                    .map_err(invalid_snapshot_with_source)
            })
            .collect::<Result<Vec<_>, _>>()?;
        let compiled = view.choices(*choices)?;
        let same_choices = compiled.len() == pending.choices.len()
            && compiled
                .iter()
                .zip(&pending.choices)
                .all(|(compiled, saved)| compiled.id.as_str() == saved.id);
        if structure_unchanged && !same_choices {
            // Choice IDs are part of the structure, so they cannot differ.
            return Err(invalid_snapshot(
                "pending prompt choices do not match the compiled prompt",
            ));
        }
        if structure_unchanged {
            let choices = compiled
                .iter()
                .zip(availability)
                .map(|(compiled, availability)| PendingPromptChoice {
                    id: compiled.id.clone(),
                    target: compiled.target.clone(),
                    availability,
                })
                .collect();
            (
                next,
                SessionPhase::AwaitingChoice(PendingPrompt {
                    statement,
                    choices,
                    reemit_on_next: true,
                }),
                PromptResume::Kept,
            )
        } else {
            (statement, SessionPhase::Running, PromptResume::Reevaluated)
        }
    } else if let Some(pending) = &snapshot.pending_effect {
        let blocking = matches!(
            anchor.position.trail.last(),
            Some(DialogueStatementSignatureSnapshot::Effect {
                mode: DialogueEffectModeSnapshot::Blocking,
                ..
            })
        );
        if !blocking || snapshot.trace_counter == 0 {
            return Err(invalid_snapshot(
                "a pending effect must be the blocking effect before the saved position",
            ));
        }
        let request =
            effect_request_from_snapshot(&pending.request).map_err(invalid_snapshot_with_source)?;
        // The trail matched the compiled effect's signature; the saved request
        // must still ask for that effect, as exact restore requires.
        let statement = previous(next)?;
        let CompiledStatementKind::Effect(effect) = &view.statement_at(statement)?.kind else {
            return Err(invalid_snapshot(
                "relocated pending effect is not an effect",
            ));
        };
        let compiled = dialogue_effect_request(view, view.effect_at(*effect)?)?;
        if request.mode != compiled.mode
            || request.function != compiled.function
            || request.args != compiled.args
        {
            return Err(invalid_snapshot(format!(
                "pending effect request `{}` differs from its compiled effect",
                request.id
            )));
        }
        (
            next,
            SessionPhase::AwaitingEffect(PendingEffect {
                statement,
                request,
                reemit_on_next: true,
            }),
            PromptResume::None,
        )
    } else {
        (next, SessionPhase::Running, PromptResume::None)
    };

    Ok(Ok(LocatedPosition {
        frames,
        current_range: range,
        next_statement,
        phase,
        prompt,
    }))
}

/// Finds the saved position in one statement range.
fn locate(
    view: AssetView<'_>,
    range: StatementRange,
    anchor: &DialoguePositionAnchorSnapshot,
    search: &mut LandmarkSearch,
) -> Result<Result<StatementIndex, ResumeFallbackReason>, DialogueSessionSnapshotError> {
    let start = range.start.as_u32();
    let end = range_end(range)?.as_u32();
    let base = match &anchor.landmark {
        None => start,
        Some(saved) => {
            let mut found = None;
            let mut changed_kind = false;
            for index in search.candidates(view, start..end, saved) {
                let Some(landmark) = statement_landmark(view, StatementIndex::new(index))? else {
                    continue;
                };
                changed_kind |= landmark_changed_kind(landmark, saved);
                if landmark_matches(landmark, saved) {
                    if found.is_some() {
                        return Ok(Err(ResumeFallbackReason::LandmarkAmbiguous {
                            landmark: landmark_from_snapshot(saved)?,
                        }));
                    }
                    found = Some(index);
                }
            }
            match found {
                Some(index) => index + 1,
                None => {
                    let landmark = landmark_from_snapshot(saved)?;
                    // A line that became a prompt, or the reverse, is still
                    // here; it did not move, but it no longer locates the save.
                    return Ok(Err(if changed_kind || !landmark_exists(view, saved) {
                        ResumeFallbackReason::LandmarkRemoved { landmark }
                    } else {
                        ResumeFallbackReason::LandmarkMoved { landmark }
                    }));
                }
            }
        }
    };
    // Every statement between the landmark and the saved point must still be
    // there, in order and with nothing between: a line found there may have
    // followed the saved point before the patch removed what preceded it.
    for (offset, saved) in anchor.trail.iter().enumerate() {
        // The trail comes from a snapshot, so its length is not trusted to fit the asset.
        let index = u32::try_from(offset)
            .ok()
            .and_then(|offset| base.checked_add(offset))
            .filter(|index| *index < end);
        let matches = match index {
            Some(index) => matches!(
                statement_key(view, StatementIndex::new(index))?,
                StatementKey::Signature(signature) if signature_matches(&signature, saved)
            ),
            None => false,
        };
        if !matches {
            return Ok(Err(ResumeFallbackReason::StatementsChanged {
                landmark: anchor
                    .landmark
                    .as_ref()
                    .map(landmark_from_snapshot)
                    .transpose()?,
            }));
        }
    }
    // Every trail entry matched below `end`, so the statement after them fits.
    let after = u32::try_from(anchor.trail.len()).map_or(end, |length| base + length);
    Ok(Ok(StatementIndex::new(after)))
}

fn name_enclosing(
    reason: ResumeFallbackReason,
    enclosing: Option<&DialogueLandmarkSnapshot>,
) -> Result<ResumeFallbackReason, DialogueSessionSnapshotError> {
    Ok(match (reason, enclosing) {
        (ResumeFallbackReason::StatementsChanged { landmark: None }, Some(enclosing)) => {
            ResumeFallbackReason::StatementsChanged {
                landmark: Some(landmark_from_snapshot(enclosing)?),
            }
        }
        (reason, _) => reason,
    })
}

fn select_branch(
    view: AssetView<'_>,
    statement: StatementIndex,
    branch: &DialogueBranchSnapshot,
) -> Result<Option<StatementRange>, DialogueSessionSnapshotError> {
    Ok(match (&view.statement_at(statement)?.kind, branch) {
        (
            CompiledStatementKind::If {
                then_statements, ..
            },
            DialogueBranchSnapshot::Then,
        ) => Some(*then_statements),
        // An `if` without `else` compiles an empty else range. No save is
        // ever inside an empty range, so it means the branch was removed.
        (
            CompiledStatementKind::If {
                else_statements, ..
            },
            DialogueBranchSnapshot::Else,
        ) => (else_statements.len > 0).then_some(*else_statements),
        (
            CompiledStatementKind::Match { arms, .. },
            DialogueBranchSnapshot::Arm {
                variant,
                occurrence,
            },
        ) => view
            .match_arms(*arms)?
            .iter()
            .filter(|arm| match (&arm.pattern, variant) {
                (CompiledMatchPattern::Variant(compiled), Some(saved)) => compiled == saved,
                (CompiledMatchPattern::Wildcard, None) => true,
                _ => false,
            })
            .nth(*occurrence as usize)
            .map(|arm| arm.statements),
        _ => None,
    })
}

fn landmark_exists(view: AssetView<'_>, saved: &DialogueLandmarkSnapshot) -> bool {
    match saved {
        DialogueLandmarkSnapshot::Line { id } => view.has_line(id),
        DialogueLandmarkSnapshot::Prompt { line, choices } => {
            line.as_deref().is_some_and(|line| view.has_line(line))
                || choices.iter().any(|choice| view.has_choice(choice))
        }
    }
}

fn previous(index: StatementIndex) -> Result<StatementIndex, DialogueSessionSnapshotError> {
    index
        .as_u32()
        .checked_sub(1)
        .map(StatementIndex::new)
        .ok_or_else(|| invalid_snapshot("saved position has no preceding statement"))
}

fn range_end(range: StatementRange) -> Result<StatementIndex, DialogueSessionSnapshotError> {
    range
        .start
        .as_u32()
        .checked_add(range.len)
        .map(StatementIndex::new)
        .ok_or_else(|| invalid_snapshot("statement range overflows u32"))
}
