//! Extracted source order is context, not a claim about runtime traversal.
use recite_core::po::{PoCommentKind, PoDocument, PoEntry};
use std::collections::BTreeMap;
pub fn metadata(entry: &PoEntry, key: &str) -> Option<String> {
    entry
        .comments()
        .iter()
        .filter(|c| *c.kind() == PoCommentKind::Extracted)
        .find_map(|c| c.text().strip_prefix(key).map(str::trim).map(str::to_owned))
}
pub fn source(entry: &PoEntry) -> String {
    entry.plural_source_text().map_or_else(
        || entry.source_text().into(),
        |plural| format!("{}\n{plural}", entry.source_text()),
    )
}
/// A line beside an entry in its beat: who says it, when the catalogue records a speaker, and its
/// words.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NearbyLine {
    pub speaker: Option<String>,
    pub text: String,
}
pub struct Nearby<'a> {
    entries: Vec<&'a PoEntry>,
    positions: BTreeMap<&'a str, usize>,
}
impl<'a> Nearby<'a> {
    pub fn new(document: &'a PoDocument) -> Self {
        let entries: Vec<_> = document
            .entries()
            .iter()
            .filter(|e| !e.is_header() && !e.is_obsolete() && e.variant().is_none())
            .collect();
        let positions = entries
            .iter()
            .enumerate()
            .filter_map(|(i, e)| e.context().map(|c| (c, i)))
            .collect();
        Self { entries, positions }
    }
    /// The lines either side, as one comparable text each: the speaker on its own line first.
    pub fn for_entry(&self, entry: &PoEntry) -> Vec<String> {
        self.lines_for(entry)
            .into_iter()
            .map(|line| match line.speaker {
                Some(speaker) => format!("{speaker}\n{}", line.text),
                None => line.text,
            })
            .collect()
    }
    pub fn lines_for(&self, entry: &PoEntry) -> Vec<NearbyLine> {
        let base = entry
            .context()
            .unwrap_or_default()
            .split('&')
            .next()
            .unwrap_or_default();
        let Some(&index) = self.positions.get(base) else {
            return Vec::new();
        };
        [index.checked_sub(1), index.checked_add(1)]
            .into_iter()
            .flatten()
            .filter_map(|i| self.entries.get(i))
            .filter(|e| {
                metadata(e, "file:") == metadata(entry, "file:")
                    && metadata(e, "block:") == metadata(entry, "block:")
                    && metadata(entry, "block:").is_some()
            })
            .map(|e| NearbyLine {
                speaker: metadata(e, "speaker:"),
                text: source(e),
            })
            .collect()
    }
}

#[cfg(test)]
mod tests;
