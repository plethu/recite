//! Undo and redo over the document's recorded source changes.
use super::{Document, EditError};

impl Document {
    pub fn can_undo(&self) -> bool {
        self.history.can_undo()
    }
    pub fn can_redo(&self) -> bool {
        self.history.redo_change().is_some()
    }

    pub fn undo(&mut self) -> Result<bool, EditError> {
        let Some(source) = self.history.undo_source(&self.source) else {
            return Ok(false);
        };
        self.accept(source.into())?;
        self.history.did_undo();
        Ok(true)
    }
    pub fn redo(&mut self) -> Result<bool, EditError> {
        let Some(source) = self.history.redo_source(&self.source) else {
            return Ok(false);
        };
        self.accept(source.into())?;
        self.history.did_redo();
        Ok(true)
    }
    /// Estimated retained undo/redo allocation, excluding the current document.
    pub fn history_bytes(&self) -> usize {
        self.history.bytes()
    }
}
