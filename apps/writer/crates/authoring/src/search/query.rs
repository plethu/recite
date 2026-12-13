//! A find query: its words, and the declared speakers each word names.
use super::{SearchHit, word_spans, words};
use crate::SpeakerNames;
use std::ops::Range;

pub struct SearchQuery {
    /// Sorted and unique.
    words: Vec<QueryWord>,
}
pub(super) struct QueryWord {
    pub(super) word: String,
    /// Declared speakers whose display name has this word.
    named: Vec<String>,
    /// Those whose id lacks it, so the index alone doesn't find their lines by it.
    pub(super) speakers: Vec<String>,
}
/// Which forms of a hit's speaker the query matched: its id, or its display name.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SpeakerMatch {
    pub id: bool,
    pub name: bool,
}

impl SearchQuery {
    pub fn new(text: &str, speakers: &SpeakerNames) -> Self {
        let mut found: Vec<String> = words(text).collect();
        found.sort_unstable();
        found.dedup();
        let words = found
            .into_iter()
            .map(|word| {
                let named: Vec<String> = speakers
                    .named()
                    .filter(|(_, name)| words(name).any(|other| other == word))
                    .map(|(id, _)| id.to_owned())
                    .collect();
                let speakers = named
                    .iter()
                    .filter(|id| !words(id).any(|other| other == word))
                    .cloned()
                    .collect();
                QueryWord {
                    word,
                    named,
                    speakers,
                }
            })
            .collect();
        Self { words }
    }
    pub(super) fn words(&self) -> &[QueryWord] {
        &self.words
    }
    pub(super) fn has(&self, word: &str) -> bool {
        self.words
            .binary_search_by(|query| query.word.as_str().cmp(word))
            .is_ok()
    }
    pub fn speaker_match(&self, hit: &SearchHit) -> SpeakerMatch {
        SpeakerMatch {
            id: words(hit.speaker()).any(|word| self.has(&word)),
            name: self
                .words
                .iter()
                .any(|query| query.named.iter().any(|id| id == hit.speaker())),
        }
    }
    /// Where `text` has a word of the query, whole.
    pub fn marks(&self, text: &str) -> Vec<Range<usize>> {
        word_spans(text)
            .filter(|span| self.has(&text[span.clone()].to_lowercase()))
            .collect()
    }
}
