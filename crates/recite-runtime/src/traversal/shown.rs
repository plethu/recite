//! Render lines a host is already showing again, from a rebuilt asset.

use std::collections::{BTreeMap, BTreeSet};

use recite_core::{
    BlockId, LineId, LocaleId,
    compiled::{
        CompiledBlock, CompiledDialogue, CompiledStatementKind, LineIndex, SpeakerIndex,
        StatementIndex, StatementRange,
    },
};

use crate::{DialogueError, DialogueLine, DialogueSession};

use super::AssetView;
use super::output::{LocaleLookup, LocaleResolution, dialogue_line};

/// A line a host is showing, and the block to look for it in first.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ShownLine {
    block: BlockId,
    line: LineId,
}

impl ShownLine {
    /// Records `line`, which `session` has just emitted while playing `asset`.
    pub fn new(
        asset: &CompiledDialogue,
        session: &DialogueSession,
        line: &DialogueLine,
    ) -> Result<Self, DialogueError> {
        let block = AssetView::new(asset)?.block_at(session.current_block)?;
        Ok(Self {
            block: block.id.clone(),
            line: line.id.clone(),
        })
    }
}

/// Renders `shown` as the lines read in `asset`, in the same order. A line no longer there is
/// left out.
pub fn render_shown_lines(
    asset: &CompiledDialogue,
    shown: &[ShownLine],
    locale: Option<&LocaleId>,
    resolution: LocaleResolution<'_>,
) -> Result<Vec<DialogueLine>, DialogueError> {
    let view = AssetView::new(asset)?;
    let locale = LocaleLookup::from_resolution(locale, resolution);
    let hinted: BTreeSet<&BlockId> = shown.iter().map(|shown| &shown.block).collect();
    let mut found = BTreeMap::new();
    for id in hinted {
        match view.lookup_block(id.as_str()) {
            Ok(index) => find_lines(view, view.block_at(index)?, &mut found)?,
            Err(DialogueError::UnknownBlock { .. }) => {}
            Err(error) => return Err(error),
        }
    }
    let moved =
        |shown: &ShownLine| !found.contains_key(&shown.line) && view.has_line(shown.line.as_str());
    if shown.iter().any(moved) {
        for block in &asset.blocks {
            find_lines(view, block, &mut found)?;
        }
    }
    shown
        .iter()
        .filter_map(|shown| found.get(&shown.line))
        .map(|(line, default_speaker)| dialogue_line(view, *line, *default_speaker, locale))
        .collect()
}

/// Each line by its ID, with its block's default speaker.
type FoundLines<'a> = BTreeMap<&'a LineId, (LineIndex, Option<SpeakerIndex>)>;

fn find_lines<'a>(
    view: AssetView<'a>,
    block: &CompiledBlock,
    found: &mut FoundLines<'a>,
) -> Result<(), DialogueError> {
    for_each_line(view, block.statements, &mut |line| {
        found.insert(&view.line_at(line)?.id, (line, block.default_speaker));
        Ok(())
    })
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
