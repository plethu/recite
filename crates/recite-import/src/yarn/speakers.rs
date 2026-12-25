//! The speaker each name in a script stands for.
use std::collections::BTreeMap;

use recite_core::lexical::is_name;
use recite_core::schema::ProjectSchema;

use crate::builder::speaker_value;
use crate::names::source_name;

pub(super) struct Speakers {
    /// Whether the import writes a schema with each speaker's name.
    keeps_names: bool,
    /// Each ID with the name it was first used for.
    names: BTreeMap<String, String>,
}

impl Speakers {
    pub(super) const fn new(keeps_names: bool) -> Self {
        Self {
            keeps_names,
            names: BTreeMap::new(),
        }
    }

    /// The name of each speaker whose ID is different.
    pub(super) fn display_names(&self) -> BTreeMap<String, String> {
        let names = self.names.iter().filter(|(id, name)| id != name);
        names.map(|(id, name)| (id.clone(), name.clone())).collect()
    }

    /// The ID of the speaker called `name`, and what to report when that changes who's speaking.
    pub(super) fn id(
        &mut self,
        name: &str,
        schema: Option<&ProjectSchema>,
    ) -> (String, Option<String>) {
        if let Some(schema) = schema
            && !schema.speakers.contains_key(name)
            && let Some((id, _)) = schema
                .speakers
                .iter()
                .find(|(_, speaker)| speaker.display_name.as_deref() == Some(name))
        {
            return (id.clone(), None);
        }
        let id = match schema {
            Some(_) => bare(name),
            None if is_name(name) => name.to_owned(),
            None => source_name(name),
        };
        let first = self
            .names
            .entry(id.clone())
            .or_insert_with(|| name.to_owned());
        let change = if first != name {
            Some(format!(
                "`{first}` and `{name}` are now the same speaker, `{id}`."
            ))
        } else if id != name && !self.keeps_names {
            Some(format!(
                "The speaker `{name}` is now `{id}`. To show the original name, use it as the \
                 speaker's `display_name` in your schema."
            ))
        } else {
            None
        };
        (id, change)
    }
}

/// `name` with `_` for anything that can't be in a header.
fn bare(name: &str) -> String {
    name.chars()
        .map(|character| {
            let mut text = [0; 4];
            if speaker_value(character.encode_utf8(&mut text)) {
                character
            } else {
                '_'
            }
        })
        .collect()
}
