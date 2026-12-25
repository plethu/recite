use std::collections::BTreeMap;

use super::{PoDocument, PoEntry, refresh::base_context};

/// The translations a catalogue holds that the game would play, by context.
#[derive(Clone, Debug, Default)]
pub struct PlayableTranslations<'a> {
    by_context: BTreeMap<&'a str, PlayableTranslation<'a>>,
}

#[derive(Clone, Debug)]
pub struct PlayableTranslation<'a> {
    entry: &'a PoEntry,
    forms: Vec<&'a str>,
}

impl<'a> PlayableTranslations<'a> {
    #[must_use]
    pub fn of(catalog: &'a PoDocument) -> Self {
        let by_context = catalog
            .entries()
            .iter()
            .filter_map(|entry| Some((entry.context()?, PlayableTranslation::of(entry)?)))
            .collect();
        Self { by_context }
    }

    /// The translation of `context`, unless it's of other source text. `source` is the text and
    /// then any plural text, with their escapes.
    pub fn get<'s>(
        &self,
        context: &str,
        source: impl IntoIterator<Item = &'s str>,
    ) -> Option<&PlayableTranslation<'a>> {
        self.by_context
            .get(context)
            .filter(|translation| translation.is_of(source))
    }

    /// Every translation with the context it's for, which a variant such as `id&formal` shares with
    /// `id`.
    pub fn iter(&self) -> impl Iterator<Item = (&'a str, &PlayableTranslation<'a>)> {
        self.by_context
            .iter()
            .map(|(&context, translation)| (base_context(context), translation))
    }
}

impl<'a> PlayableTranslation<'a> {
    /// Whether it translates `source`, which is the text and then any plural text.
    pub fn is_of<'s>(&self, source: impl IntoIterator<Item = &'s str>) -> bool {
        std::iter::once(self.entry.source_text())
            .chain(self.entry.plural_source_text())
            .eq(source)
    }

    fn of(entry: &'a PoEntry) -> Option<Self> {
        // A fuzzy entry is a translation of earlier source, which the game doesn't play.
        if entry.is_header()
            || entry.is_obsolete()
            || entry.flags().iter().any(|flag| flag == "fuzzy")
        {
            return None;
        }
        let forms = if entry.is_plural() {
            entry
                .plural_translations()
                .iter()
                .map(|form| form.text())
                .collect::<Vec<_>>()
        } else {
            entry.translation().into_iter().collect()
        };
        let complete = !forms.is_empty() && forms.iter().all(|form| !form.is_empty());
        complete.then_some(Self { entry, forms })
    }

    #[must_use]
    pub const fn entry(&self) -> &'a PoEntry {
        self.entry
    }

    /// The translated text, or one text for each plural form.
    #[must_use]
    pub fn forms(&self) -> &[&'a str] {
        &self.forms
    }
}
