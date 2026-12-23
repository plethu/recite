//! Source-ordered word index for project passage navigation; never executes dialogue.
mod excerpt;
pub use excerpt::passage_excerpt;
mod results;
use recite_compiler::authoring::{Interrupted, SavedDocument, WorkControl};
mod region;
use region::{HitIndex, RegionIndex};
pub use results::SearchResults;
mod document;
use document::DocumentIndex;
mod query;
pub use query::{SearchQuery, SpeakerMatch};
use region::Postings;
use std::{ops::Range, sync::Arc};

/// Prose belongs to this saved snapshot; its context is shared with neighbouring hits.
#[derive(Clone, Debug, PartialEq)]
pub struct SearchHit {
    origin: Arc<HitOrigin>,
    /// Frozen author-visible identity, when this saved passage can be selected.
    pub passage: Option<recite_core::StableId>,
    pub text: Box<str>,
}
/// Consecutive hits in one block with one speaker share a single context.
#[derive(Debug, PartialEq)]
struct HitOrigin {
    document: Arc<str>,
    beat: Arc<str>,
    speaker: Arc<str>,
}
impl SearchHit {
    #[must_use]
    pub fn document(&self) -> &str {
        &self.origin.document
    }
    #[must_use]
    pub fn beat(&self) -> &str {
        &self.origin.beat
    }
    #[must_use]
    pub fn speaker(&self) -> &str {
        &self.origin.speaker
    }
}
/// Where each run of letters, digits and underscores in `text` is.
fn word_spans(text: &str) -> impl Iterator<Item = Range<usize>> + '_ {
    let is_word = |c: char| c.is_alphanumeric() || c == '_';
    let mut characters = text.char_indices().peekable();
    std::iter::from_fn(move || {
        let (start, _) = characters.find(|(_, c)| is_word(*c))?;
        let end = loop {
            match characters.peek() {
                Some(&(_, c)) if is_word(c) => {
                    characters.next();
                }
                Some(&(end, _)) => break end,
                None => break text.len(),
            }
        };
        Some(start..end)
    })
}
fn words(text: &str) -> impl Iterator<Item = String> + '_ {
    word_spans(text).map(|span| text[span].to_lowercase())
}
/// Per-document immutable shards let saves replace only the changed index.
#[derive(Clone, Default)]
pub struct SearchIndex {
    documents: Vec<(String, Arc<DocumentIndex>)>,
}
impl SearchIndex {
    pub fn build(documents: &[SavedDocument]) -> Self {
        let mut index = Self {
            documents: Vec::with_capacity(documents.len()),
        };
        for document in documents {
            index.add_document(document);
        }
        index
    }

    /// Check parse and indexing boundaries; publish only a complete index.
    pub fn build_with_control(
        documents: &[SavedDocument],
        control: &dyn WorkControl,
    ) -> Result<Self, Interrupted> {
        control.checkpoint()?;
        let shards = recite_compiler::authoring::map_in_order(
            documents,
            |document| document.text().len(),
            control,
            |document| {
                control.checkpoint()?;
                let shard = DocumentIndex::build_with_control(document, control)?;
                control.checkpoint()?;
                Ok((document.key().as_str().to_owned(), Arc::new(shard)))
            },
        )?;
        Ok(Self { documents: shards })
    }

    fn add_document(&mut self, document: &SavedDocument) {
        self.documents.push((
            document.key().as_str().to_owned(),
            Arc::new(DocumentIndex::build(document, None)),
        ));
    }
    pub fn replace_document(&mut self, document: &SavedDocument) {
        if let Some((_, index)) = self
            .documents
            .iter_mut()
            .find(|(key, _)| key == document.key().as_str())
        {
            *index = Arc::new(DocumentIndex::build(document, Some(index)));
        } else {
            self.add_document(document);
        }
    }
    pub fn len(&self) -> usize {
        self.documents
            .iter()
            .flat_map(|(_, d)| &d.shards)
            .map(|r| r.index.hits.len())
            .sum()
    }
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
    pub fn search(&self, query: &SearchQuery, limit: usize) -> (usize, Vec<SearchHit>) {
        self.search_with(query, limit, |document, id| document.hit(id).clone())
    }
    /// Immutable result handles retain their saved index shards, including across saves.
    pub fn search_results(&self, query: &SearchQuery, limit: usize) -> SearchResults {
        let (total, hits) = self.search_with(query, limit, |document, id| results::SearchMatch {
            document: document.clone(),
            index: id,
        });
        SearchResults::new(total, hits)
    }
    fn search_with<T>(
        &self,
        query: &SearchQuery,
        limit: usize,
        mut hit: impl FnMut(&Arc<RegionIndex>, HitIndex) -> T,
    ) -> (usize, Vec<T>) {
        // Reuse one query workspace across all immutable shards.
        let mut postings = Postings::with_capacity(query.words().len());
        let mut count = 0;
        let mut hits = Vec::new();
        for (_, document) in &self.documents {
            for shard in &document.shards {
                let region = &shard.index;
                let remaining = limit.saturating_sub(hits.len());
                count += region.search(query, &mut postings, remaining, |id| {
                    hits.push(hit(region, id))
                });
            }
        }
        (count, hits)
    }
}

#[cfg(test)]
mod tests;
