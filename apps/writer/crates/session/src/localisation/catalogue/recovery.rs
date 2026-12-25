//! PO recovery retains the original source so changed disk content stays a conflict.
use super::*;
use crate::recovery::{Snapshot, SnapshotStore};
use serde::{Deserialize, Serialize};
#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub struct SnapshotData {
    version: u32,
    source: Arc<String>,
    drafts: Arc<Vec<(usize, Arc<Draft>)>>,
}
impl Snapshot for SnapshotData {
    type Encoding = ();

    fn valid_version(&self) -> bool {
        self.version == 1
    }
}
impl Catalogue {
    pub fn open_recoverable(path: &Path) -> Result<Self, String> {
        Self::open_recoverable_with_tags(path, &DeclaredTags::default())
    }
    /// [`Self::open_recoverable`], for a catalogue whose translations have to keep `tags`.
    pub fn open_recoverable_with_tags(path: &Path, tags: &DeclaredTags) -> Result<Self, String> {
        let mut value = Self::open_with_tags(path, tags)?;
        let store = SnapshotStore::<SnapshotData>::open(path).map_err(|e| e.to_string())?;
        if let Some(snapshot) = store.snapshot() {
            let document = PoDocument::parse_with_tags(
                path.to_string_lossy(),
                snapshot.source.as_str(),
                tags.clone(),
            )
            .map_err(|e| e.to_string())?;
            value = Self::from_document(path, document);
            for (index, draft) in snapshot.drafts.iter() {
                let id = PoEntryId::new(*index);
                let entry = value
                    .document
                    .entry(id)
                    .ok_or("Recovery refers to a missing PO entry")?;
                if entry.is_header() || entry.is_obsolete() {
                    return Err("Invalid recovered PO entry".into());
                }
                value.update(id, draft.as_ref().clone());
            }
        }
        value.recovery = Some(store);
        Ok(value)
    }
    pub fn recovery_snapshot(&self) -> Option<SnapshotData> {
        self.dirty().then(|| SnapshotData {
            version: 1,
            source: self.document.source_snapshot(),
            drafts: Arc::new(
                self.drafts
                    .iter()
                    .map(|(id, d)| (id.index(), d.clone()))
                    .collect(),
            ),
        })
    }
    pub fn queue_recovery(&mut self) {
        let snapshot = self.recovery_snapshot();
        if let Some(store) = &mut self.recovery {
            self.recovery_failure = store.queue(snapshot).err().map(|e| e.to_string());
        }
    }
    pub fn flush_recovery(&mut self) -> Result<(), String> {
        self.require_idle_save()?;
        let snapshot = self.recovery_snapshot();
        if let Some(store) = &mut self.recovery {
            store.persist(snapshot).map_err(|e| e.to_string())?;
        }
        self.recovery_failure = None;
        Ok(())
    }
    /// Flush the last admitted snapshot without reading possibly quarantined catalogue state.
    pub fn flush_admitted_recovery(&mut self) -> Result<(), String> {
        self.require_idle_save()?;
        if let Some(store) = &mut self.recovery {
            let snapshot = store.snapshot().cloned();
            store.persist(snapshot).map_err(|error| error.to_string())?;
        }
        self.recovery_failure = None;
        Ok(())
    }
    pub fn recovery_error(&self) -> Option<String> {
        self.recovery_failure
            .clone()
            .or_else(|| self.recovery.as_ref().and_then(SnapshotStore::error))
    }
    pub fn adopt(&mut self, mut next: Self) -> Result<(), String> {
        self.require_idle_save()?;
        next.recovery = self.recovery.take();
        *self = next;
        self.flush_recovery()
    }
}

#[cfg(test)]
mod tests;
