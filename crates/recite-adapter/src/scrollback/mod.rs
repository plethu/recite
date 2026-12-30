//! Opt-in history of dialogue confirmed by the host's presentation layer.
//!
//! Keep a [`Presentation`] with the visible UI item and reuse it for any
//! repeated confirmation. Request another only when a new item becomes visible.
//! For a prompt refresh or resume, reuse the existing lead-in presentation if
//! it was already shown. The host saves that UI state alongside its pending queue.
//! Record a selected response from the displayed prompt on successful acceptance.
//! A response echo that repeats this confirmation reuses its presentation slot.
//! A read handle grants access to the displayed text.
//!
//! ```
//! # use std::num::NonZeroU64;
//! # use recite_adapter::scrollback::{DisplayedText, HistoryBranchId, Retention, Scrollback};
//! # use recite_core::{LineId, compiled::CompiledAssetId};
//! # fn main() -> Result<(), Box<dyn std::error::Error>> {
//! let mut log = Scrollback::new(HistoryBranchId::new(NonZeroU64::MIN), Retention::All);
//! let slot = log.presentation();
//! let visible = log.record_line(
//!     slot,
//!     CompiledAssetId::new("station")?,
//!     LineId::new("greeting")?,
//!     DisplayedText::new("The night train is ready.", None),
//! )?;
//! assert_eq!(log.get(visible)?.displayed().text, "The night train is ready.");
//! # Ok(())
//! # }
//! ```

mod entry;
mod read;
mod save;
mod selection;

use std::{
    collections::{BTreeSet, VecDeque},
    num::NonZeroU64,
};

use recite_core::{LineId, compiled::CompiledAssetId};
use serde::{Deserialize, Serialize};
use thiserror::Error;

pub use entry::{AuthoredText, DisplayedText, HistoryEntry};
pub use save::ScrollbackSave;
pub use selection::AcceptedChoice;

/// Host-assigned identity of one writable incarnation of a scrollback.
/// Use a fresh value for every new scrollback and every fork or load that can
/// write new entries. Keep the allocator outside any state the game can rewind.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct HistoryBranchId(NonZeroU64);

impl HistoryBranchId {
    #[must_use]
    pub const fn new(value: NonZeroU64) -> Self {
        Self(value)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash, Serialize, Deserialize)]
#[serde(transparent)]
struct Position(NonZeroU64);

impl Position {
    const FIRST: Self = Self(NonZeroU64::MIN);

    fn advance(self, count: usize) -> Option<Self> {
        Some(Self(self.0.checked_add(u64::try_from(count).ok()?)?))
    }

    fn offset_from(self, first: Self) -> Option<usize> {
        usize::try_from(self.0.get().checked_sub(first.0.get())?).ok()
    }
}

/// A retained occurrence can be read by this handle across a save and load.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Occurrence {
    branch: HistoryBranchId,
    position: Position,
}

/// Single-use append position. Keep it with the UI item through repeat callbacks.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Presentation(Occurrence);

/// The host can change this limit without changing any retained handle.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub enum Retention {
    All,
    /// Keep only this many entries. Zero still advances presentation positions.
    Latest {
        max_entries: usize,
    },
}

#[derive(Debug, Error, PartialEq, Eq)]
#[non_exhaustive]
pub enum ScrollbackError {
    #[error("presentation is already confirmed, expired, or belongs to another history")]
    StalePresentation,
    #[error("occurrence is no longer retained or belongs to another history")]
    StaleOccurrence,
    #[error("no more occurrence positions are available")]
    PositionExhausted,
    #[error("loading scrollback requires a fresh history branch")]
    ReusedBranch,
}

/// Host-owned, presentation-ordered scrollback. Reads borrow saved values and
/// require no session, locale provider, or game context.
#[derive(Debug)]
pub struct Scrollback {
    branch: HistoryBranchId,
    next: Position,
    retention: Retention,
    entries: VecDeque<HistoryEntry>,
    decisions: BTreeSet<Position>,
}

impl Scrollback {
    #[must_use]
    pub fn new(branch: HistoryBranchId, retention: Retention) -> Self {
        Self {
            branch,
            next: Position::FIRST,
            retention,
            entries: VecDeque::new(),
            decisions: BTreeSet::new(),
        }
    }

    /// Reserve the current append position just before confirming a visible item.
    /// Present one item at a time. Only the first append at this position succeeds.
    #[must_use]
    pub const fn presentation(&self) -> Presentation {
        Presentation(Occurrence {
            branch: self.branch,
            position: self.next,
        })
    }

    /// Confirm a visible line, including a prompt lead-in. Call this when the
    /// item reaches the screen, independently of the batch that produced it.
    pub fn record_line(
        &mut self,
        presentation: Presentation,
        asset: CompiledAssetId,
        id: LineId,
        displayed: DisplayedText,
    ) -> Result<Occurrence, ScrollbackError> {
        self.append(presentation, AuthoredText::Line { asset, id }, displayed)
    }

    /// Confirm the accepted response once. If an echo presents the response,
    /// use its final display values here. Supply its authored line ID for an
    /// explicit echo. A later, separately visible line can be recorded as a line.
    pub fn record_choice(
        &mut self,
        presentation: Presentation,
        accepted: AcceptedChoice,
        echo_line: Option<LineId>,
        displayed: DisplayedText,
    ) -> Result<Occurrence, ScrollbackError> {
        self.append(
            presentation,
            AuthoredText::Choice {
                asset: accepted.asset,
                id: accepted.id,
                echo_line,
            },
            displayed,
        )
    }

    fn append(
        &mut self,
        presentation: Presentation,
        authored: AuthoredText,
        displayed: DisplayedText,
    ) -> Result<Occurrence, ScrollbackError> {
        if presentation != self.presentation() {
            return Err(ScrollbackError::StalePresentation);
        }
        let occurrence = presentation.0;
        self.next = self
            .next
            .advance(1)
            .ok_or(ScrollbackError::PositionExhausted)?;
        self.trim_to_fit(1);
        if !matches!(self.retention, Retention::Latest { max_entries: 0 }) {
            if authored.is_choice() {
                self.decisions.insert(occurrence.position);
            }
            self.entries.push_back(HistoryEntry {
                occurrence,
                authored,
                displayed,
            });
        }
        Ok(occurrence)
    }

    pub fn set_retention(&mut self, retention: Retention) {
        self.retention = retention;
        self.trim_to_fit(0);
        if let Retention::Latest { max_entries } = retention {
            self.entries.shrink_to(max_entries);
        }
    }

    fn trim_to_fit(&mut self, incoming_entries: usize) {
        if let Retention::Latest { max_entries: limit } = self.retention {
            let keep = limit.saturating_sub(incoming_entries);
            while self.entries.len() > keep {
                if let Some(entry) = self.entries.pop_front()
                    && entry.authored.is_choice()
                {
                    self.decisions.remove(&entry.occurrence.position);
                }
            }
        }
    }
}
