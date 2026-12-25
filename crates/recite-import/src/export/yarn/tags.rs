//! What follows a tag's name as Yarn Spinner's markup.
use super::names::is_letter_or_digit;

/// What follows a tag's name in Yarn: `=value`, then ` name=value` pairs. `None` when Yarn can't
/// read them.
pub(super) fn properties(attributes: &str) -> Option<String> {
    let mut properties = String::new();
    let mut rest = attributes;
    if let Some(text) = rest.strip_prefix('=') {
        let (value, after) = value_at(text)?;
        properties.extend(["=", &value]);
        rest = after;
    }
    loop {
        rest = rest.trim_start();
        if rest.is_empty() {
            return Some(properties);
        }
        let (name, after) = rest.split_once('=')?;
        let is_name = name.starts_with(is_letter_or_digit)
            && name
                .chars()
                .all(|character| character == '_' || is_letter_or_digit(character));
        if !is_name {
            return None;
        }
        let (value, after) = value_at(after)?;
        properties.extend([" ", name, "=", &value]);
        rest = after;
    }
}

/// The value at the start of `text` as Yarn has it, and what follows it.
fn value_at(text: &str) -> Option<(String, &str)> {
    let (value, after, is_quoted) = match text.strip_prefix('"') {
        Some(quoted) => {
            let (value, after) = quoted.split_once('"')?;
            (value, after, true)
        }
        None => {
            let end = text.find(char::is_whitespace).unwrap_or(text.len());
            (&text[..end], &text[end..], false)
        }
    };
    let ends = after.is_empty() || after.starts_with(char::is_whitespace);
    if !ends || value.contains(['"', '\\', '{', '}', '\n']) || value.is_empty() && !is_quoted {
        return None;
    }
    let value = if !is_quoted && (is_word(value) || is_number(value)) {
        value.to_owned()
    } else {
        format!("\"{value}\"")
    };
    Some((value, after))
}

/// Whether Yarn reads `text` as one value without quotes. It reads a number from a leading digit.
fn is_word(text: &str) -> bool {
    text.starts_with(char::is_alphabetic) && text.chars().all(is_letter_or_digit)
}

fn is_number(text: &str) -> bool {
    let digits =
        |text: &str| !text.is_empty() && text.bytes().all(|character| character.is_ascii_digit());
    let number = text.trim_prefix('-');
    match number.split_once('.') {
        Some((whole, fraction)) => digits(whole) && digits(fraction),
        None => digits(number),
    }
}
