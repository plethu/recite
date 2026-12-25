//! The speaker each name in a script stands for.
use std::collections::BTreeMap;

use recite_core::schema::ProjectSchema;

use crate::builder::speaker_value;

#[derive(Default)]
pub(super) struct Speakers {
    /// Each ID with the name it was first used for.
    names: BTreeMap<String, String>,
}

impl Speakers {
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
        let id = name
            .chars()
            .map(|character| {
                let mut text = [0; 4];
                if speaker_value(character.encode_utf8(&mut text)) {
                    character
                } else {
                    '_'
                }
            })
            .collect::<String>();
        let first = self
            .names
            .entry(id.clone())
            .or_insert_with(|| name.to_owned());
        let change = if first != name {
            Some(format!(
                "`{first}` and `{name}` are now the same speaker, `{id}`."
            ))
        } else if id != name {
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
