use std::collections::BTreeMap;
use std::ops::RangeInclusive;

use recite_core::{
    DocumentKey, SourceLineIndex, SourcePosition,
    ast::{SourceFile, Statement},
};

use super::EditorHint;
use crate::authoring::AuthoringQuery;

pub(super) fn find(
    file: &SourceFile,
    index: &SourceLineIndex,
    incoming: Option<&BTreeMap<&str, usize>>,
    lines: &RangeInclusive<u32>,
) -> Vec<EditorHint> {
    let mut hints = Vec::new();
    for block in &file.blocks {
        let header = block.span.start;
        if lines.contains(&header.line())
            && let Some(incoming) = incoming
            && let Some(at) = line_end(index, header)
        {
            let count = incoming.get(block.id.as_str()).copied().unwrap_or(0);
            // The default block is entered without a link, so none leading to it is expected.
            if count > 0 || !block.is_default {
                hints.push(EditorHint::IncomingLinks { at, count });
            }
        }
        if let Some(speaker) = &block.default_speaker {
            inherited_speakers(&block.statements, speaker.as_str(), lines, &mut hints);
        }
    }
    hints
}

impl AuthoringQuery<'_> {
    /// For each block in `key`, how many targets in the project resolve to it, counted as Find
    /// References counts them. `None` when a document those targets could be in was not fully
    /// read, since the count would then be a guess.
    pub(super) fn incoming_links(&self, key: &DocumentKey) -> Option<BTreeMap<&str, usize>> {
        if !self.project_complete {
            return None;
        }
        let mut counts = BTreeMap::new();
        for source in self.documents() {
            let mut relevant = source.key() == key;
            for reference in source.summary().block_references() {
                let resolves_here = reference
                    .file()
                    .map_or(source.key() == key, |file| file == key.as_str());
                if resolves_here {
                    relevant = true;
                    *counts.entry(reference.block_id().as_str()).or_default() += 1;
                }
            }
            if relevant && !source.participation().block_references().is_complete() {
                return None;
            }
        }
        Some(counts)
    }
}

/// The point after the last visible character on the line of `position`.
fn line_end(index: &SourceLineIndex, position: SourcePosition) -> Option<SourcePosition> {
    let line = index.line(usize::try_from(position.line()).ok()?.checked_sub(1)?)?;
    let start = index.byte_offset(SourcePosition::new(position.line(), 1).ok()?)?;
    index.position_for_byte_offset(start + line.trim_end().len())
}

fn inherited_speakers(
    statements: &[Statement],
    speaker: &str,
    lines: &RangeInclusive<u32>,
    hints: &mut Vec<EditorHint>,
) {
    for statement in statements {
        match statement {
            Statement::Line(line) => {
                // Right after the `>`, where the project writes `speaker=`.
                if line.speaker.is_none()
                    && lines.contains(&line.span.start.line())
                    && let Some(at) = line.span.start.column().checked_add(1)
                    && let Ok(at) = SourcePosition::new(line.span.start.line(), at)
                {
                    hints.push(EditorHint::InheritedSpeaker {
                        at,
                        speaker: speaker.to_owned(),
                    });
                }
                inherited_speakers(&line.statements, speaker, lines, hints);
            }
            Statement::Choice(choice) => {
                inherited_speakers(&choice.statements, speaker, lines, hints);
            }
            Statement::If(branch) => {
                inherited_speakers(&branch.then_statements, speaker, lines, hints);
                inherited_speakers(&branch.else_statements, speaker, lines, hints);
            }
            Statement::Match(branch) => {
                for arm in &branch.arms {
                    inherited_speakers(&arm.statements, speaker, lines, hints);
                }
            }
            Statement::Divert(_) | Statement::Effect(_) | Statement::Comment(_) => {}
        }
    }
}
