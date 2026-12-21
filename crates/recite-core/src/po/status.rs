//! What a translator still has to do for a source entry, without refreshing the catalogue first.
use std::collections::BTreeMap;

use super::refresh::{base_context, contexts};
use super::{PoDocument, PoEntry, PoRefreshError, PoReviewState};

/// What a catalogue refresh would leave a translator to do for one entry.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum PoAttention {
    /// The source has the entry but the catalogue does not.
    Missing,
    /// The catalogue has the entry, which would be in this state.
    Review(PoReviewState),
}

impl PoAttention {
    /// Whether a person still has to act on the entry.
    #[must_use]
    pub const fn needs_attention(self) -> bool {
        match self {
            Self::Missing => true,
            Self::Review(state) => state.needs_attention(),
        }
    }
}

impl PoEntry {
    /// The review state a refresh against this source wording would leave the record in.
    #[must_use]
    pub fn review_state_for(
        &self,
        source_text: &str,
        plural_source_text: Option<&str>,
    ) -> PoReviewState {
        let changed =
            self.source_text() != source_text || self.plural_source_text() != plural_source_text;
        match self.review_state() {
            PoReviewState::Untranslated => PoReviewState::Untranslated,
            _ if changed => PoReviewState::SourceChanged,
            state => state,
        }
    }
}

/// A catalogue indexed by source context, for checking entries one at a time as they are edited.
#[derive(Clone, Debug)]
pub struct PoStatusIndex {
    document: PoDocument,
    /// Active entries by the context they follow, variants included, in catalogue order.
    entries: BTreeMap<String, Vec<usize>>,
}

impl PoStatusIndex {
    /// Fails, as a refresh does, when the catalogue's contexts are missing or repeated.
    pub fn new(document: PoDocument) -> Result<Self, PoRefreshError> {
        contexts(&document)?;
        let mut entries = BTreeMap::<String, Vec<usize>>::new();
        for (index, entry) in document.entries().iter().enumerate() {
            if entry.is_header() || entry.is_obsolete() {
                continue;
            }
            let base = base_context(entry.context().unwrap_or_default());
            entries.entry(base.to_owned()).or_default().push(index);
        }
        Ok(Self { document, entries })
    }

    #[must_use]
    pub const fn document(&self) -> &PoDocument {
        &self.document
    }

    /// Each catalogue entry that translates `context`, its variants included, and what it needs.
    /// The default translation is listed as missing when the catalogue has only variants.
    pub fn attention<'a>(
        &'a self,
        context: &'a str,
        source_text: &'a str,
        plural_source_text: Option<&'a str>,
    ) -> impl Iterator<Item = (&'a str, PoAttention)> + 'a {
        let entries = self.entries.get(context).map_or(&[][..], Vec::as_slice);
        let found = entries.iter().map(move |&index| {
            let entry = &self.document.entries()[index];
            (
                entry.context().unwrap_or_default(),
                PoAttention::Review(entry.review_state_for(source_text, plural_source_text)),
            )
        });
        let missing = found.clone().all(|(found, _)| found != context);
        found.chain(missing.then_some((context, PoAttention::Missing)))
    }
}
