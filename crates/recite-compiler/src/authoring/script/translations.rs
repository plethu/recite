//! The translations a catalogue holds that the game would play.

use std::collections::BTreeMap;

use recite_core::po::PoDocument;

/// An active catalogue entry with a translation, beside the source it translates.
pub(super) struct Translation<'a> {
    pub(super) source: Vec<&'a str>,
    pub(super) forms: Vec<&'a str>,
}

pub(super) fn translations(catalog: &PoDocument) -> BTreeMap<&str, Translation<'_>> {
    catalog
        .entries()
        .iter()
        // A fuzzy entry is a translation of earlier source, which the game doesn't play.
        .filter(|entry| {
            !entry.is_header()
                && !entry.is_obsolete()
                && !entry.flags().iter().any(|flag| flag == "fuzzy")
        })
        .filter_map(|entry| {
            let forms = if entry.is_plural() {
                entry
                    .plural_translations()
                    .iter()
                    .map(|form| form.text())
                    .collect::<Vec<_>>()
            } else {
                entry.translation().into_iter().collect()
            };
            if forms.is_empty() || forms.iter().any(|form| form.is_empty()) {
                return None;
            }
            let source = std::iter::once(entry.source_text())
                .chain(entry.plural_source_text())
                .collect();
            Some((entry.context()?, Translation { source, forms }))
        })
        .collect()
}
