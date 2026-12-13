//! A find result's heading, its place then who says its line, set as one line of text the row
//! shortens from the place, and what its row says to assistive technology.
use super::*;
use crate::presentation::emphasis;
use recite_writer_model::{SearchHit, SearchQuery, SpeakerNames};
#[cfg(test)]
mod tests;

/// Where a find result's line is and who says it.
pub struct Found {
    pub file: String,
    pub beat: String,
    pub speaker: Option<FoundSpeaker>,
    /// Where the query's words fall, whole, in the result's quote.
    pub quote: Vec<Range<usize>>,
}
pub struct FoundSpeaker {
    /// The name Writer shows.
    pub name: String,
    /// The id the script stores.
    pub id: String,
    /// Where the query's words fall in the name, where the query matched what the name shows.
    pub marks: Vec<Range<usize>>,
    /// Whether the heading sets the id after the name: the query matched the id alone, and the
    /// name doesn't show it.
    pub shows_id: bool,
}
impl FoundSpeaker {
    pub fn new(hit: &SearchHit, query: &SearchQuery, speakers: &SpeakerNames) -> Option<Self> {
        let id = hit.speaker();
        if id.is_empty() {
            return None;
        }
        let matched = query.speaker_match(hit);
        let name = speakers.name(id);
        let name_shows_id = name != speakers.display_name(id) || !speakers.shows_id(id);
        Some(Self {
            marks: if matched.name || (matched.id && name_shows_id) {
                query.marks(name)
            } else {
                Vec::new()
            },
            shows_id: matched.id && !matched.name && !name_shows_id,
            name: name.to_owned(),
            id: id.to_owned(),
        })
    }
}
/// A find result's heading as one line of text, with the parts its row sets apart.
pub struct Heading {
    pub text: String,
    /// The file then the beat, which the row shortens in that order to keep the speaker whole.
    pub place: [Range<usize>; 2],
    /// The speaker's id and its brackets, set after the name in muted ink.
    pub id: Option<Range<usize>>,
    /// Where the heading marks the query.
    pub marks: Vec<Range<usize>>,
}
impl Found {
    /// The heading for `query`: "file · beat · Name (id)", the place marked where the query
    /// appears in it and the speaker where the query matched it.
    pub fn heading(&self, query: &str) -> Heading {
        let mut text = self.file.clone();
        let file = 0..text.len();
        text.push_str(" · ");
        let beat = text.len()..text.len() + self.beat.len();
        text.push_str(&self.beat);
        let mut marks = emphasis::ranges(&text, query);
        let mut id = None;
        if let Some(speaker) = &self.speaker {
            text.push_str(" · ");
            let name = text.len();
            text.push_str(&speaker.name);
            marks.extend(
                speaker
                    .marks
                    .iter()
                    .map(|range| name + range.start..name + range.end),
            );
            if speaker.shows_id {
                let bracket = text.len() + 1;
                text.push_str(" (");
                let start = text.len();
                text.push_str(&speaker.id);
                marks.push(start..text.len());
                text.push(')');
                id = Some(bracket..text.len());
            }
        }
        Heading {
            text,
            place: [file, beat],
            id,
            marks,
        }
    }
    /// The heading as a listener hears it: the place, then the speaker's name and any id it
    /// shows as separate phrases.
    fn spoken(&self) -> String {
        let mut spoken = format!("{} · {}", self.file, self.beat);
        if let Some(speaker) = &self.speaker {
            spoken.push_str(" · ");
            spoken.push_str(&speaker.name);
            if speaker.shows_id {
                spoken.push_str(", ");
                spoken.push_str(&speaker.id);
            }
        }
        spoken
    }
}
impl Entry {
    /// What the row says to assistive technology: its heading, then the `quote` it shows or the
    /// speaker id it sets beside the name, each a separate phrase.
    pub fn spoken(&self, quote: Option<&str>) -> String {
        let heading = self
            .found
            .as_ref()
            .map_or_else(|| self.title.clone(), Found::spoken);
        let after = match (&self.item, quote) {
            (_, Some(quote)) if !quote.is_empty() => Some(quote),
            (Item::Speaker(_), _) if !self.detail.is_empty() => Some(self.detail.as_str()),
            _ => None,
        };
        match after {
            Some(after) => format!("{heading}, {after}"),
            None => heading,
        }
    }
}
