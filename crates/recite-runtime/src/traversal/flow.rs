use recite_core::compiled::{BlockIndex, StatementIndex, StatementRange};

use crate::event::DialogueEvent;
use crate::session::{SessionPhase, StatementFrame};
use crate::{DialogueError, DialogueSession};

use super::trace::{DialogueTrace, TraversalStep};
use super::{AssetView, malformed};

pub(super) fn finish_scene(session: &mut DialogueSession) -> Result<DialogueEvent, DialogueError> {
    session.phase = SessionPhase::Ended;
    if let Some(root_frame) = session.continuation_stack.first() {
        session.current_range = root_frame.range;
    }
    session.next_statement = range_end_statement(session.current_range)?;
    session.continuation_stack.clear();
    // ast-grep-ignore: hot-path-allocation -- once per scene: the End event owns its effects.
    let deferred_effects = session.deferred_effects().to_vec();
    session.emit(DialogueEvent::End { deferred_effects })
}

pub(super) fn enter_block(
    asset: AssetView<'_>,
    session: &mut DialogueSession,
    block_index: BlockIndex,
    trace: Option<&DialogueTrace>,
) -> Result<(), DialogueError> {
    let block = asset.block_at(block_index)?;
    session.current_block = block_index;
    session.current_range = block.statements;
    session.next_statement = block.statements.start;
    session.continuation_stack.clear();
    if let Some(trace) = trace {
        trace.record_step(TraversalStep::EnteredBlock(block_index));
    }

    Ok(())
}

pub(super) fn enter_statement_range(
    asset: AssetView<'_>,
    session: &mut DialogueSession,
    range: StatementRange,
    continuation: StatementIndex,
) -> Result<(), DialogueError> {
    asset.statement_range(range)?;
    session.continuation_stack.push(StatementFrame {
        range: session.current_range,
        next_statement: continuation,
    });
    session.current_range = range;
    session.next_statement = range.start;

    Ok(())
}

pub(super) fn next_statement_after(index: StatementIndex) -> Result<StatementIndex, DialogueError> {
    index
        .as_u32()
        .checked_add(1)
        .map(StatementIndex::new)
        .ok_or_else(|| malformed("statement index overflowed".to_owned()))
}

fn range_end_statement(range: StatementRange) -> Result<StatementIndex, DialogueError> {
    range
        .start
        .as_u32()
        .checked_add(range.len)
        .map(StatementIndex::new)
        .ok_or_else(|| malformed("statement range end overflowed".to_owned()))
}
