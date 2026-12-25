//! What's left for the author to convert.
use super::lower::{Lowered, Lowering, Place};
use super::provenance;
use super::syntax::SourceLine;
use crate::ImportError;
use crate::dialogue::statements::Statement as Record;

/// `lines` as they're written, without the indentation they share.
pub(super) fn todo(
    place: Place<'_>,
    lines: &[SourceLine<'_>],
) -> Result<Record<'static>, ImportError> {
    let is_blank = |line: &SourceLine<'_>| line.text.trim().is_empty();
    let start = lines.iter().position(|line| !is_blank(line)).unwrap_or(0);
    let end = lines.iter().rposition(|line| !is_blank(line));
    let lines = &lines[start..end.map_or(start, |end| end + 1)];
    let indent =
        |line: &SourceLine<'_>| line.text.len() - line.text.trim_start_matches([' ', '\t']).len();
    let written = lines.iter().filter(|line| !is_blank(line));
    let shared = written.map(indent).min().unwrap_or(0);
    let text = |line: &SourceLine<'_>| {
        let text = line.text.get(shared..).unwrap_or_default();
        text.trim_end().to_owned()
    };
    Ok(Record::Todo {
        passage: lines.iter().map(text).collect(),
        provenance: provenance(place.source_id, lines)?,
    })
}

impl<'s> Lowering<'_, '_, 's> {
    /// What's from `at` to `last`.
    pub(super) fn todo(
        &self,
        at: SourceLine<'s>,
        last: SourceLine<'s>,
    ) -> Result<Record<'static>, ImportError> {
        let first = self.lines.first().map_or(0, |line| line.line_number);
        let lines = at.line_number.checked_sub(first).and_then(|start| {
            let end = last.line_number.checked_sub(first)?;
            self.lines.get(start..=end)
        });
        // A comment before the node has no lines in it.
        todo(self.place, lines.unwrap_or(&[at]))
    }

    /// What `convert` gives, or none when it finds a problem. What it reports besides the problem
    /// is about dialogue that isn't there after all.
    pub(super) fn attempt<T>(
        &mut self,
        convert: impl FnOnce(&mut Self) -> Result<Option<T>, ImportError>,
    ) -> Result<Option<T>, ImportError> {
        let Lowered {
            problems,
            losses,
            changes,
            ..
        } = &self.lowered;
        let before = (problems.len(), losses.len(), changes.len());
        let converted = convert(self)?;
        if self.lowered.problems.len() == before.0 {
            return Ok(converted);
        }
        self.lowered.losses.truncate(before.1);
        self.lowered.changes.truncate(before.2);
        Ok(None)
    }
}
