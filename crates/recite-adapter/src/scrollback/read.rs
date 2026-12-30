use super::{HistoryEntry, Occurrence, Scrollback, ScrollbackError};

impl Scrollback {
    fn index(&self, occurrence: Occurrence) -> Result<usize, ScrollbackError> {
        let index = self
            .entries
            .front()
            .and_then(|first| occurrence.position.offset_from(first.occurrence.position));
        index
            .filter(|&index| {
                self.entries
                    .get(index)
                    .is_some_and(|entry| entry.occurrence == occurrence)
            })
            .ok_or(ScrollbackError::StaleOccurrence)
    }

    /// Resolve a retained occurrence in constant time.
    pub fn get(&self, occurrence: Occurrence) -> Result<&HistoryEntry, ScrollbackError> {
        Ok(&self.entries[self.index(occurrence)?])
    }

    /// Oldest first, starting strictly after the cursor, or at the oldest entry.
    pub fn forward(
        &self,
        after: Option<Occurrence>,
        limit: usize,
    ) -> Result<impl Iterator<Item = &HistoryEntry>, ScrollbackError> {
        let start = after
            .map(|cursor| self.index(cursor).map(|index| index + 1))
            .transpose()?
            .unwrap_or(0);
        Ok(self.entries.range(start..).take(limit))
    }

    /// Newest first, starting strictly before the cursor, or at the latest entry.
    pub fn backward(
        &self,
        before: Option<Occurrence>,
        limit: usize,
    ) -> Result<impl Iterator<Item = &HistoryEntry>, ScrollbackError> {
        let end = before
            .map(|cursor| self.index(cursor))
            .transpose()?
            .unwrap_or(self.entries.len());
        Ok(self.entries.range(..end).rev().take(limit))
    }

    /// Find the latest retained choice strictly before the cursor, or the latest overall.
    pub fn previous_decision(
        &self,
        before: Option<Occurrence>,
    ) -> Result<Option<&HistoryEntry>, ScrollbackError> {
        let end = match before {
            Some(cursor) => self.get(cursor)?.occurrence.position,
            None => self.next,
        };
        Ok(self
            .decisions
            .range(..end)
            .next_back()
            .and_then(|position| position.offset_from(self.entries.front()?.occurrence.position))
            .and_then(|index| self.entries.get(index)))
    }
}
