//! Where the parts of a line start and end.

/// Where the first part of `text` that `is_wanted` starts, outside braces, or its length.
pub(super) fn find(text: &str, is_wanted: impl Fn(&str) -> bool) -> usize {
    let mut depth = 0_usize;
    let mut is_escaped = false;
    for (index, character) in text.char_indices() {
        if is_escaped {
            is_escaped = false;
            continue;
        }
        if depth == 0 && is_wanted(&text[index..]) {
            return index;
        }
        match character {
            '\\' => is_escaped = true,
            '{' => depth += 1,
            '}' => depth = depth.saturating_sub(1),
            _ => {}
        }
    }
    text.len()
}

/// How the braces of a line leave a passage that has `depth` open.
pub(super) enum Braces {
    /// How many are still open.
    Open(usize),
    /// Where the last one closes.
    Closed(usize),
}

pub(super) fn braces(text: &str, mut depth: usize) -> Braces {
    let mut is_escaped = false;
    for (index, character) in text.char_indices() {
        match character {
            _ if is_escaped => is_escaped = false,
            '\\' => is_escaped = true,
            '{' => depth += 1,
            '}' if depth == 1 => return Braces::Closed(index),
            '}' => depth = depth.saturating_sub(1),
            _ => {}
        }
    }
    Braces::Open(depth)
}

/// What's in the braces at the start of `text`, and what follows them.
pub(super) fn braced(text: &str) -> Option<(&str, &str)> {
    let inner = text.strip_prefix('{')?;
    match braces(inner, 1) {
        Braces::Closed(end) => Some((&inner[..end], &inner[end + 1..])),
        Braces::Open(_) => None,
    }
}

/// Where the first brace that this line doesn't close is.
pub(super) fn unclosed(text: &str) -> Option<usize> {
    let mut at = 0;
    loop {
        at += find(&text[at..], |rest| rest.starts_with('{'));
        let rest = &text[at..];
        if rest.is_empty() {
            return None;
        }
        let (_, after) = match braced(rest) {
            Some(parts) => parts,
            None => return Some(at),
        };
        at = text.len() - after.len();
    }
}

/// A condition and what follows its colon.
pub(super) fn condition(text: &str) -> Option<(&str, &str)> {
    let mut depth = 0_usize;
    let mut in_quotes = false;
    let mut is_escaped = false;
    for (index, character) in text.char_indices() {
        match character {
            _ if is_escaped => is_escaped = false,
            '\\' => is_escaped = true,
            '"' => in_quotes.toggle(),
            _ if in_quotes => {}
            '(' | '{' => depth += 1,
            ')' | '}' => depth = depth.saturating_sub(1),
            '|' if depth == 0
                && !text[..index].ends_with('|')
                && !text[index..].starts_with("||") =>
            {
                return None;
            }
            ':' if depth == 0 => return Some((text[..index].trim(), &text[index + 1..])),
            _ => {}
        }
    }
    None
}

/// The texts between the `|` in a conditional or sequence.
pub(super) fn alternatives(text: &str) -> Vec<&str> {
    let mut alternatives = Vec::new();
    let mut rest = text;
    loop {
        let end = find(rest, |rest| rest.starts_with('|'));
        alternatives.push(&rest[..end]);
        match rest.get(end + 1..) {
            Some(after) => rest = after,
            None => return alternatives,
        }
    }
}

/// The name at the start of `text`, and what follows it.
pub(super) fn name(text: &str) -> Option<(&str, &str)> {
    let end = text
        .find(|character: char| !(character == '_' || character.is_alphanumeric()))
        .unwrap_or(text.len());
    let (name, rest) = text.split_at(end);
    let is_name = name.contains(|character: char| !character.is_ascii_digit());
    is_name.then_some((name, rest))
}

/// `text` without the word it starts with.
pub(super) fn after_word<'a>(text: &'a str, word: &str) -> Option<&'a str> {
    let rest = text.strip_prefix(word)?;
    rest.starts_with(char::is_whitespace).then(|| rest.trim())
}

/// `text` without its escapes.
pub(super) fn unescaped(text: &str) -> String {
    let mut plain = String::with_capacity(text.len());
    let mut characters = text.chars();
    while let Some(character) = characters.next() {
        match character {
            '\\' => plain.extend(characters.next()),
            _ => plain.push(character),
        }
    }
    plain
}
