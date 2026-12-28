//! The lines that a string table's rows are for.
use std::borrow::Cow;
use std::collections::BTreeMap;

use super::super::spoken::said;
use super::super::units::{Unit, from_table, in_table, units};
use crate::export::yarn_lock;
use crate::script::syntax::SourceLine;
use crate::{ImportRequest, ImportedSource, SourceMapping};

/// What Yarn Spinner's editor puts before a translation when its line changes.
const NEEDS_UPDATE: &str = "(NEEDS UPDATE) ";

pub(super) struct Lines<'a> {
    /// Each line's text in the scripts, by its ID there.
    sources: BTreeMap<Cow<'a, str>, &'a str>,
    /// What each converted line's ID is in Recite.
    ids: BTreeMap<&'a str, &'a str>,
}

pub(super) enum Row<'a> {
    Untranslated,
    /// The scripts have no such line.
    Unknown,
    /// The line is left to convert.
    Unconverted,
    Line(TranslatedLine<'a>),
}

pub(super) struct TranslatedLine<'a> {
    /// In Recite.
    pub(super) id: &'a str,
    /// Without its variables, when Recite can't show what the line does.
    pub(super) translation: Result<Vec<Unit>, String>,
    pub(super) source: Vec<Unit>,
    pub(super) is_outdated: bool,
}

impl<'a> Lines<'a> {
    pub(super) fn new(request: &ImportRequest<'a>, files: &'a [ImportedSource]) -> Self {
        let mut sources = BTreeMap::new();
        for file in request.files {
            for (index, text) in file.source.lines().enumerate() {
                let at = SourceLine {
                    line_number: index + 1,
                    text,
                };
                if let Some(spoken) = said(at)
                    && let Some(id) = spoken.id
                {
                    sources.entry(id).or_insert(spoken.original);
                }
            }
        }
        let is_said = |mapping: &&SourceMapping| {
            mapping.construct != "block" && mapping.construct != SourceMapping::TODO
        };
        let mappings = files.iter().flat_map(|file| &file.mappings).filter(is_said);
        Self {
            sources,
            ids: mappings
                .filter_map(|mapping| {
                    Some((
                        mapping.original_id.as_deref()?,
                        mapping.generated_id.as_str(),
                    ))
                })
                .collect(),
        }
    }

    pub(super) fn row(&self, id: &str, text: &str, lock: &str) -> Row<'a> {
        let mut translation = text.trim();
        let mut is_outdated = false;
        while let Some(earlier) = translation.strip_prefix(NEEDS_UPDATE.trim_end()) {
            translation = earlier.trim_start();
            is_outdated = true;
        }
        if translation.is_empty() {
            return Row::Untranslated;
        }
        let id = id.trim_prefix("line:");
        let Some(source) = self.sources.get(id) else {
            return Row::Unknown;
        };
        let Some((id, read)) = self.ids.get(id).zip(units(source).ok()) else {
            return Row::Unconverted;
        };
        let original = in_table(source);
        if translation == original {
            return Row::Untranslated;
        }
        is_outdated |= !lock.is_empty() && lock != yarn_lock(&original);
        Row::Line(TranslatedLine {
            id,
            translation: from_table(translation, source),
            source: read,
            is_outdated,
        })
    }
}
