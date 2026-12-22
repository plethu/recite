//! Render lines a host is already showing again, from a rebuilt asset.

use std::collections::{BTreeMap, BTreeSet};
use std::iter;

use recite_core::{
    LineId,
    compiled::{
        CompiledDialogue, CompiledStatementKind, LineIndex, StatementIndex, StatementRange,
    },
};

use crate::{DialogueError, DialogueLine, DialogueSession};

use super::AssetView;
use super::output::{LocaleLookup, LocaleResolution, dialogue_line};

/// Renders the lines `shown` as they read in `asset`, in the same order and in the locale of
/// `session`, which plays it. A line no longer there is left out.
pub fn render_shown_lines(
    asset: &CompiledDialogue,
    session: &DialogueSession,
    shown: &[LineId],
    resolution: LocaleResolution<'_>,
) -> Result<Vec<DialogueLine>, DialogueError> {
    let view = AssetView::new(asset)?;
    let locale = LocaleLookup::from_resolution(session.locale(), resolution);
    let mut missing: BTreeSet<&LineId> = shown
        .iter()
        .filter(|line| view.has_line(line.as_str()))
        .collect();
    let mut found = BTreeMap::new();
    // Most lines on screen come from the session's own block.
    let blocks = iter::once(view.block_at(session.current_block)?).chain(&asset.blocks);
    for block in blocks {
        if missing.is_empty() {
            break;
        }
        for_each_line(view, block.statements, &mut |line| {
            let id = &view.line_at(line)?.id;
            if missing.remove(id) {
                found.insert(id, (line, block.default_speaker));
            }
            Ok(())
        })?;
    }
    shown
        .iter()
        .filter_map(|line| found.get(line))
        .map(|(line, default_speaker)| dialogue_line(view, *line, *default_speaker, locale))
        .collect()
}

fn for_each_line(
    view: AssetView<'_>,
    range: StatementRange,
    visit: &mut impl FnMut(LineIndex) -> Result<(), DialogueError>,
) -> Result<(), DialogueError> {
    view.statement_range(range)?;
    let start = range.start.as_u32();
    for index in start..start + range.len {
        match &view.statement_at(StatementIndex::new(index))?.kind {
            CompiledStatementKind::Line(line) => visit(*line)?,
            CompiledStatementKind::If {
                then_statements,
                else_statements,
                ..
            } => {
                for_each_line(view, *then_statements, visit)?;
                for_each_line(view, *else_statements, visit)?;
            }
            CompiledStatementKind::Match { arms, .. } => {
                for arm in view.match_arms(*arms)? {
                    for_each_line(view, arm.statements, visit)?;
                }
            }
            CompiledStatementKind::Prompt { .. }
            | CompiledStatementKind::Divert(_)
            | CompiledStatementKind::Effect(_)
            | CompiledStatementKind::End => {}
        }
    }
    Ok(())
}
