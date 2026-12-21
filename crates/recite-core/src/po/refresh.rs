//! Refresh by exact context identity; never guess translation similarity.
use super::{PoDocument, PoEntry, PoEntryField, PoParseError, parser};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

#[non_exhaustive]
#[derive(Debug, thiserror::Error)]
pub enum PoRefreshError {
    #[error("catalogue refresh requires unique nonempty contexts: {0}")]
    AmbiguousContext(String),
    #[error("plural shape changed for {0}; migrate this entry explicitly")]
    PluralShape(String),
    #[error("new plural entries require valid target-language Plural-Forms metadata")]
    MissingPluralRule,
    #[error("refreshed catalogue is invalid: {0}")]
    InvalidDocument(#[from] PoParseError),
}

impl PoDocument {
    /// Refresh against a complete extracted template, retaining translations and
    /// unknown fields. Changed source is fuzzy; removed entries become obsolete.
    /// Variant contexts follow their base context when absent from the template.
    /// Headers and existing obsolete entries are preserved. No files are written.
    /// Ambiguous contexts and singular/plural shape changes fail without mutation.
    pub fn refreshed(&self, template: &Self) -> Result<Self, PoRefreshError> {
        self.refreshed_keeping(template, &BTreeSet::new())
    }

    /// Refresh as [`Self::refreshed`] does, except for the records whose context is in `kept`: a
    /// kept record stays exactly as it is, and a kept new entry is not added. A later refresh
    /// offers both again.
    pub fn refreshed_keeping(
        &self,
        template: &Self,
        kept: &BTreeSet<String>,
    ) -> Result<Self, PoRefreshError> {
        let targets = contexts(template)?;
        contexts(self)?;
        let mut matched = BTreeSet::new();
        let mut replacements = Vec::new();
        for entry in self
            .entries()
            .iter()
            .filter(|e| !e.is_header() && !e.is_obsolete())
        {
            let context = entry.context().unwrap_or_default();
            if kept.contains(context) {
                matched.insert(context);
                continue;
            }
            let target = targets
                .get(context)
                .or_else(|| targets.get(base_context(context)));
            let raw = &self.source[entry.range.clone()];
            let replacement = if let Some(target) = target {
                if entry.context() == target.context() {
                    matched.insert(target.context().unwrap_or_default());
                }
                if entry.is_plural() != target.is_plural() {
                    return Err(PoRefreshError::PluralShape(context.into()));
                }
                refresh_entry(self, entry, target)
            } else {
                raw.split_inclusive('\n')
                    .map(|line| {
                        if line.trim().is_empty() {
                            line.to_owned()
                        } else {
                            format!("#~ {line}")
                        }
                    })
                    .collect()
            };
            replacements.push((entry.range.clone(), replacement));
        }
        let mut source = String::with_capacity(self.source.len());
        let mut cursor = 0;
        for (range, replacement) in replacements {
            source.push_str(&self.source[cursor..range.start]);
            source.push_str(&replacement);
            cursor = range.end;
        }
        source.push_str(&self.source[cursor..]);
        for entry in template
            .entries()
            .iter()
            .filter(|e| !e.is_header() && !e.is_obsolete())
        {
            let context = entry.context().unwrap_or_default();
            if matched.contains(context) || kept.contains(context) {
                continue;
            }
            // A variant does not satisfy the base entry: retain a default translation too.
            // Separate the new entry from the previous one by exactly one blank line.
            if !source.is_empty() && !source.ends_with(self.line_ending) {
                source.push_str(self.line_ending);
            }
            source.push_str(self.line_ending);
            source.push_str(&new_entry(self, entry)?);
        }
        if source == *self.source {
            drop(source);
            return Ok(self.clone());
        }
        Ok(Self::parse_with_path(self.source_name.clone(), source)?)
    }
}

impl PoDocument {
    /// The catalogue with its header and only the active entries whose context, or the base of
    /// whose variant context, is in `wanted`. Entries refresh by context alone, so refreshing
    /// this against a template cut down to the same contexts gives each entry here the result a
    /// full refresh gives it. A full refresh can still fail on an entry left out, such as a
    /// plural entry whose line is no longer plural. Fails as a refresh does when the catalogue's
    /// contexts are ambiguous.
    pub fn restricted_to(&self, wanted: &BTreeSet<&str>) -> Result<Self, PoRefreshError> {
        contexts(self)?;
        let kept = |entry: &PoEntry| {
            entry.is_header()
                || (!entry.is_obsolete()
                    && entry
                        .context()
                        .is_some_and(|context| wanted.contains(base_context(context))))
        };
        let mut source = String::new();
        for entry in self.entries().iter().filter(|entry| kept(entry)) {
            if !source.is_empty() {
                if !source.ends_with(self.line_ending) {
                    source.push_str(self.line_ending);
                }
                source.push_str(self.line_ending);
            }
            source.push_str(&self.source[entry.range.clone()]);
        }
        Ok(Self::parse_with_path(self.source_name.clone(), source)?)
    }
}

/// The context a variant context such as `id&formal` follows when the template lacks it.
pub(super) fn base_context(context: &str) -> &str {
    context.split_once('&').map_or(context, |(base, _)| base)
}

pub(super) fn contexts(document: &PoDocument) -> Result<BTreeMap<&str, &PoEntry>, PoRefreshError> {
    let mut entries = BTreeMap::new();
    for entry in document
        .entries()
        .iter()
        .filter(|e| !e.is_header() && !e.is_obsolete())
    {
        let context = entry
            .context()
            .filter(|c| !c.is_empty())
            .ok_or_else(|| PoRefreshError::AmbiguousContext(String::new()))?;
        if entries.insert(context, entry).is_some() {
            return Err(PoRefreshError::AmbiguousContext(context.into()));
        }
    }
    Ok(entries)
}

fn metadata(entry: &PoEntry, ending: &str) -> String {
    entry
        .comments()
        .iter()
        .filter_map(|c| {
            let prefix = match c.kind() {
                super::PoCommentKind::Extracted => "#.",
                super::PoCommentKind::Reference => "#:",
                _ => return None,
            };
            Some(format!("{prefix} {}{ending}", c.text()))
        })
        .collect()
}

fn refresh_entry(document: &PoDocument, entry: &PoEntry, target: &PoEntry) -> String {
    let mut raw = document.source[entry.range.clone()].to_owned();
    let changed = entry.source_text() != target.source_text()
        || entry.plural_source_text() != target.plural_source_text();
    let mut edits = Vec::new();
    for (field, value) in [
        (PoEntryField::SourceText, Some(target.source_text())),
        (PoEntryField::PluralSourceText, target.plural_source_text()),
    ] {
        let existing = match field {
            PoEntryField::SourceText => Some(entry.source_text()),
            PoEntryField::PluralSourceText => entry.plural_source_text(),
            _ => None,
        };
        if value != existing
            && let Some(value) = value
            && let Ok((range, keyword, multiline, _)) = entry.edit_range(&field)
        {
            edits.push((
                range,
                parser::format_field(&keyword, value, multiline, document.line_ending, false),
            ));
        }
    }
    edits.sort_by_key(|(range, _)| std::cmp::Reverse(range.start));
    for (range, text) in edits {
        raw.replace_range(
            range.start - entry.range.start..range.end - entry.range.start,
            &text,
        );
    }
    // Only extractor-owned comments are replaced. Translator notes and vendor
    // fields, flags, previous values and formatting otherwise remain intact.
    let retained: String = raw
        .split_inclusive('\n')
        .filter(|line| {
            let line = line.trim_start();
            !line.starts_with("#.") && !line.starts_with("#:")
        })
        .collect();
    let fuzzy = if changed && !entry.flags().iter().any(|f| f == "fuzzy") {
        format!("#, fuzzy{}", document.line_ending)
    } else {
        String::new()
    };
    let mut previous = String::new();
    if changed && entry.previous().is_empty() {
        for (key, value) in [
            ("msgid", Some(entry.source_text())),
            ("msgid_plural", entry.plural_source_text()),
        ] {
            if let Some(value) = value {
                previous.push_str("#| ");
                previous.push_str(&parser::format_field(
                    key,
                    value,
                    false,
                    document.line_ending,
                    false,
                ));
                previous.push_str(document.line_ending);
            }
        }
    }
    format!(
        "{}{fuzzy}{previous}{retained}",
        metadata(target, document.line_ending)
    )
}

fn new_entry(document: &PoDocument, entry: &PoEntry) -> Result<String, PoRefreshError> {
    let ending = document.line_ending;
    let mut output = metadata(entry, ending);
    for (key, value) in [
        ("msgctxt", entry.context()),
        ("msgid", Some(entry.source_text())),
        ("msgid_plural", entry.plural_source_text()),
    ] {
        if let Some(value) = value {
            output.push_str(&parser::format_field(key, value, false, ending, false));
            output.push_str(ending);
        }
    }
    if entry.is_plural() {
        let count = document
            .headers()
            .iter()
            .find(|h| h.key().eq_ignore_ascii_case("Plural-Forms"))
            .and_then(|h| super::validate_plural_rule(h.value()).ok())
            .ok_or(PoRefreshError::MissingPluralRule)?;
        for index in 0..count {
            let _ = write!(output, "msgstr[{index}] \"\"{ending}");
        }
    } else {
        let _ = write!(output, "msgstr \"\"{ending}");
    }
    Ok(output)
}
