//! Bound emphasis work to visible snippets without splitting case-expanded Unicode characters.
use std::ops::Range;

pub fn ranges(text: &str, query: &str) -> Vec<Range<usize>> {
    let mut folded = String::new();
    let mut origins = Vec::new();
    for (start, character) in text.char_indices() {
        let end = start + character.len_utf8();
        for lower in character.to_lowercase() {
            folded.push(lower);
            origins.extend(std::iter::repeat_n(start..end, lower.len_utf8()));
        }
    }
    // Emphasis is a bounded presentation aid; search ranking still uses the complete query.
    let mut ranges = query
        .split_whitespace()
        .take(16)
        .flat_map(|word| {
            let word = word.to_lowercase();
            folded
                .match_indices(&word)
                .map(|(start, _)| origins[start].start..origins[start + word.len() - 1].end)
                .collect::<Vec<_>>()
        })
        .collect::<Vec<_>>();
    ranges.sort_by_key(|range| range.start);
    let mut merged: Vec<Range<usize>> = Vec::new();
    for range in ranges {
        if let Some(previous) = merged.last_mut()
            && range.start <= previous.end
        {
            previous.end = previous.end.max(range.end);
        } else {
            merged.push(range);
        }
    }
    merged
}

/// `text` opening near its first match, with at most `lead_limit` characters ahead of it, for a row
/// that shows only its first words. The cut falls at a word boundary and says so with an
/// ellipsis; text whose match already sits near the start is shown whole.
pub fn from_match(text: &str, query: &str, lead_limit: usize) -> String {
    ranges(text, query).first().map_or_else(
        || text.to_owned(),
        |range| lead_in(text, range.start, lead_limit),
    )
}

/// As [`from_match`], opening near the first of `marks`, which keep their place in the words.
pub fn from_marks(
    text: &str,
    marks: &[Range<usize>],
    lead_limit: usize,
) -> (String, Vec<Range<usize>>) {
    let Some(first) = marks.first() else {
        return (text.to_owned(), Vec::new());
    };
    let shown = lead_in(text, first.start, lead_limit);
    // The text shown always ends with the text from the cut on.
    let shift = |offset: usize| offset + shown.len() - text.len();
    let marks = marks
        .iter()
        .map(|mark| shift(mark.start)..shift(mark.end))
        .collect();
    (shown, marks)
}

fn lead_in(text: &str, match_start: usize, lead_limit: usize) -> String {
    let Some((cut, _)) = text[..match_start].char_indices().rev().nth(lead_limit) else {
        return text.to_owned();
    };
    let start = text[cut..match_start]
        .find(char::is_whitespace)
        .map_or(cut, |space| cut + space);
    format!("… {}", text[start..].trim_start())
}

#[cfg(test)]
mod tests;
