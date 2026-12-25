use std::collections::BTreeMap;
use std::collections::btree_map::Entry;

use recite_core::{StableId, StableIdGenerator};

use crate::Provenance;

/// Stable IDs assigned across the files of one import.
///
/// Source-tool IDs are kept when they fit Recite's grammar after lowercasing
/// (or prefixing `_` to a leading digit, as in Yarn's hex `#line:` tags), even
/// when duplicated, so validation reports the source's own collision. Other
/// records, and an ID that only matches an earlier one once lowercased, get a
/// generated ID seeded from their provenance, so re-importing the same file
/// reproduces the same IDs. Generation skips IDs already taken.
#[derive(Default)]
pub(crate) struct ImportedIds {
    /// Each assigned ID with the source tool's own, when it had one.
    occupied: BTreeMap<StableId, Option<String>>,
}

impl ImportedIds {
    pub(crate) fn assign(
        &mut self,
        file: &str,
        original: Option<&str>,
        provenance: &Provenance,
    ) -> StableId {
        if let Some(id) = original.and_then(normalised_original) {
            let holder = self
                .occupied
                .entry(id.clone())
                .or_insert_with(|| original.map(str::to_owned));
            if holder.as_deref() == original {
                return id;
            }
        }
        let mut ids = StableIdGenerator::seeded(record_seed(file, original, provenance));
        loop {
            let id = ids.next_id();
            if let Entry::Vacant(free) = self.occupied.entry(id.clone()) {
                free.insert(original.map(str::to_owned));
                return id;
            }
        }
    }
}

pub(crate) fn normalised_original(original: &str) -> Option<StableId> {
    let lowered = original.to_ascii_lowercase();
    StableId::new(lowered.clone())
        .or_else(|_| StableId::new(format!("_{lowered}")))
        .ok()
}

fn record_seed(file: &str, original: Option<&str>, provenance: &Provenance) -> u64 {
    let digest = framed_digest(&[file, &provenance.record_key, original.unwrap_or("")]);
    let mut seed = [0; 8];
    seed.copy_from_slice(&digest.as_bytes()[..8]);
    u64::from_le_bytes(seed)
}

/// Length-prefixes each value so adjacent values cannot run together.
fn framed_digest(values: &[&str]) -> blake3::Hash {
    let mut hasher = blake3::Hasher::new();
    for value in values {
        hasher.update(&(value.len() as u64).to_le_bytes());
        hasher.update(value.as_bytes());
    }
    hasher.finalize()
}
