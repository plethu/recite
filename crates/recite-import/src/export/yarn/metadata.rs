//! Metadata as Yarn Spinner's hashtags and node headers.
use recite_core::ast::{SourceMetadataEntry, SourceMetadataScalar};

use super::names::names;
use crate::export::metadata::{scalar_text, scalars};

/// Headers Yarn gives a meaning of its own.
const NODE_HEADERS: &[&str] = &["title", "when"];
/// Hashtags Yarn gives a meaning of its own.
const LINE_TAGS: &[&str] = &["line", "shadow", "lastline"];

/// One value as a hashtag without its `#`, if Yarn can read it.
pub(super) fn hashtag(key: &str, value: &SourceMetadataScalar) -> Option<String> {
    let hashtag = format!("{key}:{}", scalar_text(value));
    let fits = !LINE_TAGS.contains(&key)
        && !hashtag.contains(|character: char| {
            character.is_whitespace() || matches!(character, '#' | '$' | '<')
        });
    fits.then_some(hashtag)
}

/// A node's header line, if Yarn can read it.
pub(super) fn header(entry: &SourceMetadataEntry) -> Option<String> {
    let key = entry.key.as_str();
    let value = scalars(&entry.value)
        .map(scalar_text)
        .collect::<Vec<_>>()
        .join(" ");
    let fits = !NODE_HEADERS.contains(&key)
        && names(&[]).is_free(key)
        && !value.contains(['/', '\n', '\r']);
    fits.then(|| format!("{key}: {value}"))
}
