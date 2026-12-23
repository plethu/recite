//! Source-preserving placeholder renames in the entries one stable ID keys.
//!
//! Each placeholder in a catalogue entry names a value the game supplies, so when a line's
//! placeholder is renamed, its source text, plural source text and translations follow it,
//! including obsolete records and previous (`#|`) values. Renaming both sides keeps the entry
//! matching its line, so translations aren't marked for review.

use std::collections::BTreeMap;

use super::context_rename::{PoSourceReplacement, format_previous, keyed_on};
use super::parser::{self, PoFieldTarget, PoPreviousField};
use super::{PoDocument, PoEditError, PoEntry};
use crate::rename_placeholders;

impl PoDocument {
    /// Plans giving placeholders new names, as `renames` maps them, in every entry keyed on the
    /// stable ID `id`. Fields whose placeholders don't change, or whose braces don't parse, are left
    /// alone.
    ///
    /// Replacements are ordered by range and checked by parsing the final source, as for
    /// [`PoDocument::plan_context_rename`].
    pub fn plan_placeholder_rename(
        &self,
        id: &str,
        renames: &BTreeMap<String, String>,
    ) -> Result<Vec<PoSourceReplacement>, PoEditError> {
        let mut replacements = Vec::new();
        for entry in &self.entries {
            let (current, previous) = keyed_fields(entry, id);
            if !current && !previous {
                continue;
            }
            for field in &entry.fields {
                let applies = match field.target {
                    PoFieldTarget::Previous(_) => previous,
                    _ => current,
                };
                if !applies {
                    continue;
                }
                let Some(value) = field_value(entry, field.target) else {
                    continue;
                };
                let Ok(renamed) = rename_placeholders(value, renames) else {
                    continue;
                };
                if renamed == value {
                    continue;
                }
                let text = match field.target {
                    PoFieldTarget::Previous(_) => {
                        format_previous(&field.keyword, &renamed, field, self.line_ending)
                    }
                    _ => parser::format_field(
                        &field.keyword,
                        &renamed,
                        field.multiline,
                        self.line_ending,
                        field.obsolete,
                    ),
                };
                replacements.push(PoSourceReplacement::new(field.range.clone(), text));
            }
        }
        replacements
            .sort_by_key(|replacement| (replacement.range().start, replacement.range().end));
        self.check_replacements(&replacements)?;
        Ok(replacements)
    }
}

/// Whether the entry's current fields and its previous (`#|`) fields belong to the line `id`
/// keys. A fuzzy match across contexts leaves `#| msgctxt` naming the line the previous text came
/// from, so the current text can belong to one line and the previous text to another.
fn keyed_fields(entry: &PoEntry, id: &str) -> (bool, bool) {
    let current = entry
        .context
        .as_deref()
        .is_some_and(|context| keyed_on(context, id));
    let previous_context = entry
        .previous
        .iter()
        .find(|previous| *previous.field() == PoPreviousField::Context);
    let previous = match previous_context {
        Some(context) => keyed_on(context.value(), id),
        None => current,
    };
    (current, previous)
}

/// The text a field holds when it can carry placeholders.
fn field_value(entry: &PoEntry, target: PoFieldTarget) -> Option<&str> {
    match target {
        PoFieldTarget::SourceText => Some(&entry.source_text),
        PoFieldTarget::PluralSourceText => entry.plural_source_text.as_deref(),
        PoFieldTarget::Translation => entry
            .translation
            .as_ref()
            .map(|translation| translation.text.as_str()),
        PoFieldTarget::PluralTranslation(arm) => entry
            .plural_translations
            .iter()
            .find(|translation| translation.index == Some(arm.index()))
            .map(|translation| translation.text.as_str()),
        PoFieldTarget::Previous(
            field @ (PoPreviousField::SourceText
            | PoPreviousField::PluralSourceText
            | PoPreviousField::Translation
            | PoPreviousField::PluralTranslation(_)),
        ) => entry
            .previous
            .iter()
            .find(|previous| *previous.field() == field)
            .map(super::PoPreviousValue::value),
        PoFieldTarget::Context
        | PoFieldTarget::Previous(PoPreviousField::Context)
        | PoFieldTarget::Unknown => None,
    }
}
