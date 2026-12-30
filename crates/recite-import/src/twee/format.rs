//! Which story format a story is for.
use serde::Deserialize;

use super::harlowe;
use super::passage::Passage;
use crate::ImportFile;
use crate::export::TWEE_CREATOR as CREATOR;
use crate::names::FileIndex;
use crate::script::syntax::{Problem, SourceLine};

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
    #[serde(default, deserialize_with = "explicit_start")]
    start: Option<String>,
}

// Only an omitted start permits the default passage.
fn explicit_start<'de, D: serde::Deserializer<'de>>(input: D) -> Result<Option<String>, D::Error> {
    String::deserialize(input).map(Some)
}

pub(super) struct Start<'a> {
    pub(super) title: String,
    pub(super) file: FileIndex,
    pub(super) at: SourceLine<'a>,
}

pub(super) fn read<'a>(
    inputs: &[ImportFile<'_>],
    files: &[(Vec<Passage<'a>>, Option<SourceLine<'a>>)],
) -> Result<(Format, Option<Start<'a>>), (FileIndex, Problem<'a>)> {
    let passages = files.iter().enumerate().flat_map(|(file, (passages, _))| {
        passages
            .iter()
            .map(move |passage| (FileIndex::new(file), passage))
    });
    let texts = passages.clone().map(|(_, passage)| passage.body.text);
    let mut stories = passages.filter(|(_, passage)| passage.title == "StoryData");
    let Some((file, passage)) = stories.next() else {
        return Ok((Format::guess(texts), None));
    };
    if let Some((second, duplicate)) = stories.next() {
        let detail = if file == second {
            "This story has more than one StoryData passage. Keep only one.".to_owned()
        } else {
            format!(
                "Both `{}` and `{}` have a StoryData passage. Import each story separately by naming only its files.",
                inputs[file.get()].source_id,
                inputs[second.get()].source_id,
            )
        };
        return Err((second, Problem::new(duplicate.at, detail)));
    }
    // Serde also accepts a positional array for a struct, which could select a different start.
    if !passage.body.text.trim_start().starts_with('{') {
        let problem = Problem::new(passage.at, "StoryData must be a JSON object.");
        return Err((file, problem));
    }
    let data: StoryData = serde_json::from_str(passage.body.text).map_err(|error| {
        (
            file,
            Problem::new(passage.at, format!("Invalid StoryData: {error}")),
        )
    })?;
    let format = data.format(texts);
    let start = data.start.map(|title| Start {
        title,
        file,
        at: passage.at,
    });
    Ok((format, start))
}

impl StoryData {
    fn format<'a>(&self, texts: impl Iterator<Item = &'a str>) -> Format {
        if self.creator.as_deref() == Some(CREATOR) {
            return Format::Recite;
        }
        match self.format.as_deref().map(str::to_lowercase).as_deref() {
            Some("sugarcube") => Format::SugarCube,
            Some("harlowe") => Format::Harlowe,
            Some(_) => Format::Other,
            None => Format::guess(texts),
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
