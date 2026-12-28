//! Which story format a story is for.
use serde::Deserialize;

use super::harlowe;
use super::passage::Passage;
use crate::export::TWEE_CREATOR as CREATOR;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(super) enum Format {
    /// Also reads a story with no code.
    #[default]
    SugarCube,
    Harlowe,
    /// Recite's own export, with what Twee can't have in comments.
    Recite,
    /// Chapbook, Snowman and any others, whose code isn't read.
    Other,
}

/// The `StoryData` passage.
#[derive(Deserialize)]
struct StoryData {
    creator: Option<String>,
    format: Option<String>,
    start: Option<String>,
}

/// What a story says about itself.
#[derive(Default)]
pub(super) struct About {
    pub(super) format: Format,
    /// The title of the passage it starts at.
    pub(super) start: Option<String>,
}

impl About {
    pub(super) fn new(passages: &[Passage<'_>]) -> Self {
        let data = passages
            .iter()
            .find(|passage| passage.title == "StoryData")
            .and_then(|passage| serde_json::from_str::<StoryData>(passage.body.text).ok());
        let texts = || passages.iter().map(|passage| passage.body.text);
        let Some(data) = data else {
            return Self {
                format: Format::guess(texts()),
                start: None,
            };
        };
        if data.creator.as_deref() == Some(CREATOR) {
            return Self {
                format: Format::Recite,
                start: data.start,
            };
        }
        Self {
            format: match data.format.map(|format| format.to_lowercase()).as_deref() {
                Some("sugarcube") => Format::SugarCube,
                Some("harlowe") => Format::Harlowe,
                Some(_) => Format::Other,
                None => Format::guess(texts()),
            },
            start: data.start,
        }
    }
}

impl Format {
    /// The format whose code is in `texts`.
    pub(super) fn guess<'t>(texts: impl Iterator<Item = &'t str>) -> Self {
        let mut is_harlowe = false;
        for text in texts {
            if text.contains("<<") {
                return Self::SugarCube;
            }
            is_harlowe |= harlowe::has_macro(text);
        }
        if is_harlowe {
            Self::Harlowe
        } else {
            Self::SugarCube
        }
    }
}
