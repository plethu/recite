//! Project word lists: one word per line, `#` starts a comment line.

use std::fs;
use std::path::Path;
use std::time::SystemTime;

use crate::ProseEdit;

/// The words in one dictionary text, in file order.
pub fn parse_words(text: &str) -> impl Iterator<Item = &str> {
    text.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
}

/// The edit that appends `word` to a dictionary whose current text is
/// `existing` (`None` for a file that does not exist yet). Returns `None`
/// when the word is already listed or cannot be stored on one line.
#[must_use]
pub fn dictionary_addition(existing: Option<&str>, word: &str) -> Option<ProseEdit> {
    let word = word.trim();
    if word.is_empty() || word.contains(['\n', '\r']) || word.starts_with('#') {
        return None;
    }
    let existing = existing.unwrap_or_default();
    if parse_words(existing).any(|listed| listed == word) {
        return None;
    }
    let separator = if existing.is_empty() || existing.ends_with('\n') {
        ""
    } else {
        "\n"
    };
    Some(ProseEdit {
        range: existing.len()..existing.len(),
        replacement: format!("{separator}{word}\n"),
    })
}

/// Modification stamps of the dictionaries, used to notice edits.
pub(crate) fn stamps(paths: &[impl AsRef<Path>]) -> Vec<Option<(SystemTime, u64)>> {
    paths
        .iter()
        .map(|path| {
            fs::metadata(path)
                .ok()
                .and_then(|metadata| Some((metadata.modified().ok()?, metadata.len())))
        })
        .collect()
}
