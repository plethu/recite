//! What Writer calls each speaker the project's schema declares.
use recite_core::schema::ProjectSchema;
use std::collections::BTreeMap;
use unicode_normalization::UnicodeNormalization;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct SpeakerNames {
    declared: BTreeMap<String, Named>,
}
#[derive(Clone, Debug, PartialEq)]
struct Named {
    display: Option<String>,
    shown: String,
}

impl SpeakerNames {
    pub fn new(schema: Option<&ProjectSchema>) -> Self {
        let Some(schema) = schema else {
            return Self::default();
        };
        let reading = |id: &str, display: Option<&str>| comparable(display.unwrap_or(id));
        let mut sharing = BTreeMap::<String, usize>::new();
        for (id, speaker) in &schema.speakers {
            *sharing
                .entry(reading(id, speaker.display_name.as_deref()))
                .or_default() += 1;
        }
        let declared = schema
            .speakers
            .iter()
            .map(|(id, speaker)| {
                let display = speaker.display_name.clone();
                let shown = match &display {
                    Some(name) if sharing[&reading(id, Some(name))] > 1 => format!("{name} ({id})"),
                    Some(name) => name.clone(),
                    None => id.clone(),
                };
                (id.clone(), Named { display, shown })
            })
            .collect();
        Self { declared }
    }
    /// What every surface calls speaker `id`: its display name, with the id after it where two
    /// declared speakers would otherwise read the same, or the id when the schema gives no name.
    pub fn name<'a>(&'a self, id: &'a str) -> &'a str {
        self.declared
            .get(id)
            .map_or(id, |named| named.shown.as_str())
    }
    /// The display name alone, or the id, for a surface that sets the id beside it.
    pub fn display_name<'a>(&'a self, id: &'a str) -> &'a str {
        self.declared
            .get(id)
            .and_then(|named| named.display.as_deref())
            .unwrap_or(id)
    }
    /// Whether a surface that sets the id beside the display name shows it: the two differ by
    /// more than case.
    pub fn shows_id(&self, id: &str) -> bool {
        comparable(self.display_name(id)) != comparable(id)
    }
    /// Declared speakers that have a display name, as `(id, display name)`.
    pub fn named(&self) -> impl Iterator<Item = (&str, &str)> {
        self.declared
            .iter()
            .filter_map(|(id, named)| Some((id.as_str(), named.display.as_deref()?)))
    }
    /// Declared speakers' ids, in the order of their display names.
    pub fn ordered(&self) -> Vec<&str> {
        let mut ids: Vec<&str> = self.declared.keys().map(String::as_str).collect();
        ids.sort_by_cached_key(|id| (comparable(self.display_name(id)), *id));
        ids
    }
}

/// How two names compare when deciding whether they read the same.
fn comparable(name: &str) -> String {
    name.nfc().flat_map(char::to_lowercase).collect()
}

#[cfg(test)]
mod tests;
