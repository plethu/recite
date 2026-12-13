//! The project's speakers as Writer names and offers them.
use crate::{Document, EditError, PassageKind, SpeakerNames};

impl Document {
    /// Names from the last valid schema the project loaded.
    pub fn speaker_names(&self) -> &SpeakerNames {
        self.project.speakers()
    }
    /// The speakers a line may take: the declared ones in name order, then any this scene uses
    /// that are not declared, in scene order.
    pub fn speakers(&self) -> Result<Vec<String>, EditError> {
        let mut speakers: Vec<String> = self
            .speaker_names()
            .ordered()
            .into_iter()
            .map(str::to_owned)
            .collect();
        for passage in self.passage_snapshot()?.iter() {
            if let PassageKind::Dialogue {
                speaker: Some(speaker),
            } = &passage.kind
                && !speakers.contains(speaker)
            {
                speakers.push(speaker.clone());
            }
        }
        Ok(speakers)
    }
}
