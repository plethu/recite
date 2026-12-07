//! Human-readable choices shared by native presentation adapters.
#[derive(Clone, PartialEq)]
pub struct PickerOption {
    pub value: String,
    pub title: String,
    pub detail: String,
    /// Human-facing tag or context, independent of the opaque selection value.
    pub annotation: String,
}

pub fn destinations(beats: Vec<String>) -> Vec<PickerOption> {
    beats
        .into_iter()
        .map(|value| PickerOption {
            title: value.clone(),
            value,
            detail: "Beat in this scene".into(),
            annotation: String::new(),
        })
        .chain(std::iter::once(PickerOption {
            value: "END".into(),
            title: "End conversation".into(),
            detail: "Finish this conversation".into(),
            annotation: String::new(),
        }))
        .collect()
}

/// A line's possible speakers as `(name, id)`: each titled by its name, with the id the script
/// stores beside it when the two differ, so a writer who knows the id still finds it.
pub fn speakers(speakers: impl IntoIterator<Item = (String, String)>) -> Vec<PickerOption> {
    speakers
        .into_iter()
        .map(|(name, value)| PickerOption {
            detail: if name == value {
                String::new()
            } else {
                value.clone()
            },
            title: name,
            value,
            annotation: String::new(),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_speaker_shows_its_id_beside_its_name_only_when_they_differ() {
        let options = speakers([
            ("Ivo Marsh".to_owned(), "ivo".to_owned()),
            ("lea".to_owned(), "lea".to_owned()),
        ]);
        let shown: Vec<_> = options
            .iter()
            .map(|option| {
                (
                    option.title.as_str(),
                    option.detail.as_str(),
                    option.value.as_str(),
                )
            })
            .collect();
        assert_eq!(shown, [("Ivo Marsh", "ivo", "ivo"), ("lea", "", "lea")]);
    }
}
