//! A find result's heading, its place then who says its line, set as one line of text the row
//! shortens from the place, and what its row says to assistive technology.
use super::*;
use crate::presentation::emphasis;
#[cfg(test)]
mod tests;

/// Where a find result's line is and who says it.
pub struct Found {
    pub file: String,
    pub beat: String,
    pub speaker: Option<FoundSpeaker>,
}
pub struct FoundSpeaker {
    /// The name Writer shows.
    pub name: String,
    /// The id the script stores.
    pub id: String,
    /// Whether the query matched the id, which the index searches instead of the name.
    pub matched: bool,
}
impl FoundSpeaker {
    /// Whether the heading sets the id after the name: the query found the line by it, and the
    /// name doesn't already show it.
    pub fn shows_id(&self) -> bool {
        self.matched && !self.name.to_lowercase().contains(&self.id.to_lowercase())
    }
}
/// A find result's heading as one line of text, with the parts its row sets apart.
pub struct Heading {
    pub text: String,
    /// The file then the beat, which the row shortens in that order to keep the speaker whole.
    pub place: [Range<usize>; 2],
    /// The speaker's id, set after the name in muted ink.
    pub id: Option<Range<usize>>,
    /// Where the heading marks the query.
    pub marks: Vec<Range<usize>>,
}
impl Found {
    /// The heading for `query`: "file · beat · Name id". The place and id are marked where the
    /// query appears; the name only where it shows a matched id, since the index never searched
    /// names.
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
            if speaker.shows_id() {
                text.push(' ');
                let start = text.len();
                text.push_str(&speaker.id);
                marks.extend(
                    emphasis::ranges(&speaker.id, query)
                        .into_iter()
                        .map(|range| start + range.start..start + range.end),
                );
                id = Some(start..text.len());
            } else if speaker.matched {
                marks.extend(
                    emphasis::ranges(&speaker.name, &speaker.id)
                        .into_iter()
                        .map(|range| name + range.start..name + range.end),
                );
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
            if speaker.shows_id() {
                spoken.push_str(", ");
                spoken.push_str(&speaker.id);
            }
        }
        spoken
    }
}
impl Entry {
    /// What the row says to assistive technology: its heading, then the `quote` it shows, or a
    /// speaker's id where it differs from the name by more than case, each a separate phrase.
    pub fn spoken(&self, quote: Option<&str>) -> String {
        let heading = self
            .found
            .as_ref()
            .map_or_else(|| self.title.clone(), Found::spoken);
        let after = match (&self.item, quote) {
            (_, Some(quote)) if !quote.is_empty() => Some(quote),
            (Item::Speaker(_), _)
                if !self.detail.is_empty()
                    && self.detail.to_lowercase() != heading.to_lowercase() =>
            {
                Some(self.detail.as_str())
            }
            _ => None,
        };
        match after {
            Some(after) => format!("{heading}, {after}"),
            None => heading,
        }
    }
}
