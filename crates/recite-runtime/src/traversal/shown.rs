//! Render lines a host is already showing again, from a rebuilt asset.

use std::collections::{BTreeMap, BTreeSet};
use std::iter;

use recite_core::{
    LineId,
    compiled::{DialogueRef, LineIndex, StatementIndex, StatementRange, views::StatementKindView},
};

use crate::{DialogueError, DialogueLine, DialogueSession};

use super::AssetView;
use super::output::{LocaleLookup, LocaleResolution, dialogue_line};

/// Renders the lines `shown` as they read in `asset`, in the same order and in the locale of
/// `session`, which plays it. A line no longer there is left out.
pub fn render_shown_lines<'a>(
    asset: impl Into<DialogueRef<'a>>,
    session: &DialogueSession,
    shown: &[LineId],
    resolution: LocaleResolution<'_>,
) -> Result<Vec<DialogueLine>, DialogueError> {
    let view = AssetView::new(asset)?;
    let locale = LocaleLookup::from_resolution(session.locale(), resolution);
    let mut missing = BTreeSet::new();
    for line in shown {
        if view.line_row(line.as_str())?.is_some() {
            missing.insert(line.as_str());
        }
    }
    let mut found = BTreeMap::new();
    // Most lines on screen come from the session's own block.
    let blocks = iter::once(Ok(view.block_at(session.current_block)?))
        .chain(view.dialogue().blocks().iter());
    for block in blocks {
        if missing.is_empty() {
            break;
        }
        let block = block?;
        for_each_line(view, block.statements, &mut |line| {
            let id = view.line_at(line)?.id;
            if missing.remove(id) {
                found.insert(id, (line, block.default_speaker));
            }
            Ok(())
        })?;
    }
    shown
        .iter()
        .filter_map(|line| found.get(line.as_str()))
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
            StatementKindView::Line(line) => visit(*line)?,
            StatementKindView::If {
                then_statements,
                else_statements,
                ..
            } => {
                for_each_line(view, *then_statements, visit)?;
                for_each_line(view, *else_statements, visit)?;
            }
            StatementKindView::Match { arms, .. } => {
                for arm in view.match_arms(*arms)?.iter() {
                    for_each_line(view, arm?.statements, visit)?;
                }
            }
            StatementKindView::Prompt { .. }
            | StatementKindView::Divert(_)
            | StatementKindView::Effect(_)
            | StatementKindView::End => {}
        }
    }
    Ok(())
}
