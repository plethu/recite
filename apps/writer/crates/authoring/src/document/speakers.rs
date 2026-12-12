//! What Writer calls each speaker, from the project's schema.
use crate::Document;

impl Document {
    /// What Writer calls speaker `id`: the schema's display name for it, or the id itself when the
    /// schema gives none. The schema is the last valid one the project loaded.
    pub fn speaker_name<'a>(&'a self, id: &'a str) -> &'a str {
        self.schema()
            .and_then(|schema| schema.speakers.get(id))
            .and_then(|speaker| speaker.display_name.as_deref())
            .unwrap_or(id)
    }
}
