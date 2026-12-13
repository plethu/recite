//! Human-readable choices shared by native presentation adapters.
use recite_writer_model::SpeakerNames;
#[cfg(test)]
mod tests;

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

/// A line's possible speakers, each titled by its display name with the id the script stores
/// beside it, so a writer who knows the id still finds it.
pub fn speakers(ids: Vec<String>, names: &SpeakerNames) -> Vec<PickerOption> {
    ids.into_iter()
        .map(|value| PickerOption {
            title: names.display_name(&value).to_owned(),
            detail: if names.shows_id(&value) {
                value.clone()
            } else {
                String::new()
            },
            value,
            annotation: String::new(),
        })
        .collect()
}
