//! Wording and plural guidance derive from one PO entry and its current form count.
use super::{Catalogue, MsgId, wording};
use crate::localisation::target::document_language;
use recite_core::po::{PoDocument, PoEntryId};
use std::sync::{Arc, Weak};

mod plural;
pub use plural::PluralGuide;

pub struct Wording {
    pub entry: PoEntryId,
    pub context: String,
    pub caption: String,
}
pub struct EntryDetails {
    pub wordings: Vec<Wording>,
    pub plural: PluralGuide,
}
pub(super) struct Cache {
    document: Weak<PoDocument>,
    entry: PoEntryId,
    forms: usize,
    details: Arc<EntryDetails>,
}
impl Catalogue {
    /// Typing and review changes reuse this immutable projection. PO adoption or
    /// a changed arm count replaces it; callers can retain older snapshots safely.
    pub fn entry_details(&self, id: PoEntryId) -> Option<Arc<EntryDetails>> {
        let entry = self.document.entry(id)?;
        if entry.is_header() || entry.is_obsolete() {
            return None;
        }
        let forms = self.drafts.get(&id).map_or_else(
            || {
                if entry.is_plural() {
                    entry.plural_translations().len()
                } else {
                    1
                }
            },
            |draft| draft.forms.len(),
        );
        let mut cache = self.entry_cache.borrow_mut();
        if let Some(cache) = cache.as_ref()
            && cache.entry == id
            && cache.forms == forms
            && Weak::ptr_eq(&cache.document, &Arc::downgrade(&self.document))
        {
            return Some(cache.details.clone());
        }
        let root = entry
            .context()
            .and_then(|context| context.split('&').next());
        let wordings = self
            .document
            .entries()
            .iter()
            .filter(|entry| {
                !entry.is_obsolete()
                    && !entry.is_header()
                    && root.is_some()
                    && entry
                        .context()
                        .and_then(|context| context.split('&').next())
                        == root
            })
            .map(|entry| Wording {
                entry: entry.id(),
                context: entry.context().unwrap_or_default().into(),
                caption: entry
                    .variant()
                    .map_or_else(|| wording(MsgId::WriterDefaultWording), str::to_owned),
            })
            .collect();
        let details = Arc::new(EntryDetails {
            wordings,
            plural: if entry.is_plural() {
                PluralGuide::prepare(
                    self.plural_rule(),
                    forms,
                    document_language(&self.document).ok().flatten().as_ref(),
                )
            } else {
                PluralGuide::Singular
            },
        });
        *cache = Some(Cache {
            document: Arc::downgrade(&self.document),
            entry: id,
            forms,
            details: details.clone(),
        });
        Some(details)
    }
}

#[cfg(test)]
mod tests;
