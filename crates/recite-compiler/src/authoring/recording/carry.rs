//! Keeping recorded work current when a rewrite changes how lines are written but not what is said.

use std::collections::BTreeMap;

use recite_core::recording::{RecordingRevision, RecordingSidecar};

use super::RecordingItem;

/// The sidecar with each stored revision that matched a line `before` a rewrite moved to the same
/// line's revision `after` it, or `None` when nothing moves. Takes made against an older revision
/// stay on it, so work that was already stale stays stale.
#[must_use]
pub fn carry_recording_revisions(
    sidecar: &RecordingSidecar,
    before: &[RecordingItem],
    after: &[RecordingItem],
) -> Option<RecordingSidecar> {
    let before = revisions(before);
    let after = revisions(after);
    let moved = |id: &str, stored: &str| -> Option<&RecordingRevision> {
        let old = before.get(id)?;
        let new = after.get(id)?;
        (old.as_str() == stored && old != new).then_some(new)
    };
    let mut carried = sidecar.clone();
    let mut changed = false;
    for (id, item) in &mut carried.items {
        if let Some(new) = item
            .revision
            .as_deref()
            .and_then(|stored| moved(id, stored))
        {
            item.revision = Some(new.as_str().to_owned());
            changed = true;
        }
        for take in &mut item.takes {
            if let Some(new) = moved(id, &take.revision) {
                take.revision = new.as_str().to_owned();
                changed = true;
            }
        }
    }
    changed.then_some(carried)
}

fn revisions(items: &[RecordingItem]) -> BTreeMap<&str, &RecordingRevision> {
    items
        .iter()
        .filter_map(|item| Some((item.id.as_str(), item.revision.as_ref()?)))
        .collect()
}

#[cfg(test)]
mod tests;
