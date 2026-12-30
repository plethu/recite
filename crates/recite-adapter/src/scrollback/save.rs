use serde::{Deserialize, Serialize};

use super::{HistoryBranchId, HistoryEntry, Position, Retention, Scrollback, ScrollbackError};
use std::collections::{BTreeSet, VecDeque};

const FORMAT_VERSION: u16 = 1;

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Wire<Entries> {
    version: u16,
    branch: HistoryBranchId,
    next: Position,
    entries: Entries,
}

/// A validated, independent save. Deserialize this type and supply the new
/// writer's identity and retention when opening it.
#[derive(Debug, Deserialize)]
#[serde(try_from = "Wire<VecDeque<HistoryEntry>>")]
pub struct ScrollbackSave(Wire<VecDeque<HistoryEntry>>);

impl TryFrom<Wire<VecDeque<HistoryEntry>>> for ScrollbackSave {
    type Error = &'static str;

    fn try_from(wire: Wire<VecDeque<HistoryEntry>>) -> Result<Self, Self::Error> {
        if wire.version != FORMAT_VERSION {
            return Err("unsupported scrollback format version");
        }
        if let Some(first) = wire.entries.front() {
            let start = first.occurrence.position;
            let valid =
                wire.entries.iter().enumerate().all(|(offset, entry)| {
                    start.advance(offset) == Some(entry.occurrence.position)
                });
            if !valid || start.advance(wire.entries.len()) != Some(wire.next) {
                return Err("invalid scrollback positions");
            }
        }
        let mut branches = BTreeSet::new();
        let mut previous = None;
        for entry in &wire.entries {
            let branch = entry.occurrence.branch;
            if previous == Some(branch) {
                continue;
            }
            if previous == Some(wire.branch) || !branches.insert(branch) {
                return Err("invalid scrollback branch order");
            }
            previous = Some(branch);
        }
        Ok(Self(wire))
    }
}

impl ScrollbackSave {
    /// Open independently of runtime state. Existing handles retain their meaning.
    /// A fresh branch prevents handles from later versions of this save from
    /// resolving to newly written entries at the same positions.
    pub fn open(
        self,
        branch: HistoryBranchId,
        retention: Retention,
    ) -> Result<Scrollback, ScrollbackError> {
        let Wire {
            branch: previous_branch,
            next,
            entries,
            ..
        } = self.0;
        if branch == previous_branch
            || entries
                .iter()
                .any(|entry| entry.occurrence.branch == branch)
        {
            return Err(ScrollbackError::ReusedBranch);
        }
        let decisions = entries
            .iter()
            .filter(|entry| entry.authored.is_choice())
            .map(|entry| entry.occurrence.position)
            .collect();
        let mut scrollback = Scrollback {
            branch,
            next,
            retention,
            entries,
            decisions,
        };
        scrollback.set_retention(retention);
        Ok(scrollback)
    }
}

impl Scrollback {
    /// Borrow the versioned save. Serialize it independently of the driver
    /// snapshot and store the two under the host's own save policy.
    #[must_use]
    pub fn save(&self) -> impl Serialize + '_ {
        Wire {
            version: FORMAT_VERSION,
            branch: self.branch,
            next: self.next,
            entries: &self.entries,
        }
    }
}
