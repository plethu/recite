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
            title: value.to_string(),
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

/// A line's possible speakers, each by its id.
pub fn speakers(speakers: Vec<String>) -> Vec<PickerOption> {
    speakers
        .into_iter()
        .map(|value| PickerOption {
            title: value.clone(),
            value,
            detail: "Speaker".into(),
            annotation: String::new(),
        })
        .collect()
}

/// A source file as Writer names it: its path as written, without the `.recite` every source has.
pub fn document_name(key: &str) -> &str {
    key.strip_suffix(".recite").unwrap_or(key)
}
