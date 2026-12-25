//! Metadata as Yarn Spinner's hashtags and node headers.
use recite_core::ast::{SourceMetadataEntry, SourceMetadataScalar, SourceMetadataValue};

use super::names::Names;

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
        && Names::new(&[]).is_free(key)
        && !value.contains(['/', '\n', '\r']);
    fits.then(|| format!("{key}: {value}"))
}

pub(super) fn scalars(value: &SourceMetadataValue) -> impl Iterator<Item = &SourceMetadataScalar> {
    match value {
        SourceMetadataValue::Scalar(scalar) => std::slice::from_ref(scalar),
        SourceMetadataValue::Array(scalars) => scalars.as_slice(),
    }
    .iter()
}

fn scalar_text(scalar: &SourceMetadataScalar) -> String {
    match scalar {
        SourceMetadataScalar::Symbol(text) | SourceMetadataScalar::StringLiteral(text) => {
            text.clone()
        }
        SourceMetadataScalar::Integer(number) => number.to_string(),
        SourceMetadataScalar::Float(number) => number.to_string(),
        SourceMetadataScalar::Bool(value) => value.to_string(),
    }
}
