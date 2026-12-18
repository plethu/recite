//! Which statements of a range might be a saved landmark.
//!
//! A landmark matches only a statement that holds one of its line or choice IDs, so the
//! statements holding none of them can be passed over without being read.

use std::ops::Range;

use recite_core::compiled::CompiledStatementKind;

use crate::session_snapshot::{DialogueLandmarkSnapshot, SnapshotCache};
use crate::traversal::AssetView;

/// What resuming at many points of one asset would otherwise derive again each time: what
/// snapshots need, and how saved landmarks are found.
#[derive(Default)]
pub(crate) struct ResumeCache {
    pub(crate) snapshot: SnapshotCache,
    pub(crate) landmarks: LandmarkSearch,
}

impl ResumeCache {
    /// A cache for resuming at many points of its asset, which indexes the asset's landmarks
    /// rather than scanning for each.
    pub(crate) fn for_many_resumes() -> Self {
        Self {
            snapshot: SnapshotCache::default(),
            landmarks: LandmarkSearch::Indexed(None),
        }
    }
}

/// How a saved landmark's candidates are found.
#[derive(Default)]
pub(crate) enum LandmarkSearch {
    /// Every statement of the range, which needs no setup: for resuming once.
    #[default]
    Scan,
    /// The statements holding one of the landmark's IDs, from an index of the asset built on
    /// first use: for resuming at many points of one asset.
    Indexed(Option<LandmarkIndex>),
}

/// Each statement holding a line or a choice, by that row, sorted for lookup.
pub(crate) struct LandmarkIndex {
    lines: Vec<(u32, u32)>,
    choices: Vec<(u32, u32)>,
}

/// The statements to compare with a saved landmark, in statement order.
pub(crate) enum Candidates {
    Range(Range<u32>),
    Listed(std::vec::IntoIter<u32>),
}

impl Iterator for Candidates {
    type Item = u32;

    fn next(&mut self) -> Option<u32> {
        match self {
            Self::Range(range) => range.next(),
            Self::Listed(listed) => listed.next(),
        }
    }
}

impl LandmarkSearch {
    /// The statements in `range` that might be `saved`. Every statement that is not among them
    /// holds none of its IDs.
    pub(crate) fn candidates(
        &mut self,
        view: AssetView<'_>,
        range: Range<u32>,
        saved: &DialogueLandmarkSnapshot,
    ) -> Candidates {
        let Self::Indexed(index) = self else {
            return Candidates::Range(range);
        };
        let index = index.get_or_insert_with(|| LandmarkIndex::new(view));
        let mut found = Vec::new();
        let mut holding = |rows: &[(u32, u32)], row: u32| {
            let first = rows.partition_point(|(held, _)| *held < row);
            found.extend(
                rows[first..]
                    .iter()
                    .take_while(|(held, _)| *held == row)
                    .map(|(_, statement)| *statement)
                    .filter(|statement| range.contains(statement)),
            );
        };
        let (line, choices) = match saved {
            DialogueLandmarkSnapshot::Line { id } => (Some(id.as_str()), &[][..]),
            DialogueLandmarkSnapshot::Prompt { line, choices } => {
                (line.as_deref(), choices.as_slice())
            }
        };
        if let Some(row) = line.and_then(|line| view.line_row(line)) {
            holding(&index.lines, row.as_u32());
        }
        for row in choices.iter().filter_map(|choice| view.choice_row(choice)) {
            holding(&index.choices, row.as_u32());
        }
        found.sort_unstable();
        found.dedup();
        Candidates::Listed(found.into_iter())
    }
}

impl LandmarkIndex {
    fn new(view: AssetView<'_>) -> Self {
        let mut lines = Vec::new();
        let mut choices = Vec::new();
        for (statement, compiled) in (0_u32..).zip(view.statements()) {
            match &compiled.kind {
                CompiledStatementKind::Line(line) => lines.push((line.as_u32(), statement)),
                CompiledStatementKind::Prompt {
                    line,
                    choices: range,
                } => {
                    if let Some(line) = line {
                        lines.push((line.as_u32(), statement));
                    }
                    let start = range.start.as_u32();
                    let rows = start..start.saturating_add(range.len);
                    choices.extend(rows.map(|choice| (choice, statement)));
                }
                _ => {}
            }
        }
        lines.sort_unstable();
        choices.sort_unstable();
        Self { lines, choices }
    }
}
