//! Rename's commit point is an observed atomic replacement, before directory durability.
use super::*;
use recite_writer_model::RenameChange;
use std::io::Write;

pub(in crate::project) enum Checkpoint {
    Durable,
    WrittenWithWarning(FileError),
}
impl Checkpoint {
    pub(in crate::project) fn result(self) -> Result<(), FileError> {
        match self {
            Self::Durable => Ok(()),
            Self::WrittenWithWarning(error) => Err(error),
        }
    }
}
impl ManifestDraft {
    /// Checkpoint a rename's documents with the manifest and fixtures it changes. A fixture back at
    /// its saved text is no longer unsaved.
    pub(in crate::project) fn checkpoint_files(
        &mut self,
        files: &[RenameChange],
        documents: std::collections::BTreeMap<String, crate::recovery::Recovery>,
        affected: Vec<String>,
    ) -> Result<Checkpoint, FileError> {
        let mut text = self.draft.text.clone();
        let mut fixtures = self.draft.fixtures.clone();
        for change in files {
            let name = change.document.as_str();
            if name == recite_config::PROJECT_MANIFEST_FILE {
                text.clone_from(&change.after);
                continue;
            }
            fixtures
                .entry(name.to_owned())
                .or_insert_with(|| FixtureDraft {
                    baseline: change.before.clone(),
                    text: String::new(),
                })
                .text
                .clone_from(&change.after);
        }
        fixtures.retain(|_, fixture| fixture.text != fixture.baseline);
        self.commit(
            Draft {
                version: 1,
                documents,
                affected,
                baseline: self.draft.baseline.clone(),
                text,
                fixtures,
            },
            sync_directory,
        )
    }
    pub(in crate::project) fn checkpoint_with_sync(
        &mut self,
        text: String,
        documents: std::collections::BTreeMap<String, crate::recovery::Recovery>,
        affected: Vec<String>,
        sync: impl FnOnce(&Path) -> io::Result<()>,
    ) -> Result<Checkpoint, FileError> {
        self.commit(
            Draft {
                version: 1,
                documents,
                affected,
                baseline: self.draft.baseline.clone(),
                text,
                fixtures: self.draft.fixtures.clone(),
            },
            sync,
        )
    }
    fn commit(
        &mut self,
        draft: Draft,
        sync: impl FnOnce(&Path) -> io::Result<()>,
    ) -> Result<Checkpoint, FileError> {
        let parent = self.recovery.parent().ok_or(FileError::Selection)?;
        if draft.text == draft.baseline && draft.affected.is_empty() && draft.fixtures.is_empty() {
            match std::fs::remove_file(&self.recovery) {
                Ok(()) => (),
                Err(error) if error.kind() == io::ErrorKind::NotFound => (),
                Err(error) => return Err(error.into()),
            }
        } else {
            let mut temporary = tempfile::NamedTempFile::new_in(parent)?;
            serde_json::to_writer(&mut temporary, &draft)?;
            temporary.flush()?;
            temporary.as_file().sync_all()?;
            temporary
                .persist(&self.recovery)
                .map_err(|error| error.error)?;
        }
        // Every fallible preparation is complete. A later fsync failure cannot undo replacement.
        self.draft = draft;
        self.state = PersistenceState::CheckpointCleanupPending;
        match sync(parent) {
            Ok(()) => {
                self.state = PersistenceState::Editable;
                Ok(Checkpoint::Durable)
            }
            Err(error) => Ok(Checkpoint::WrittenWithWarning(error.into())),
        }
    }
}

#[cfg(test)]
mod tests;
