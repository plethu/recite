use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;

use memchr::{memchr, memchr2};

use crate::lexical::{has_placeholder_shape, is_placeholder_name};

/// Placeholder syntax error in localisable project text.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PlaceholderSyntaxError {
    message: String,
    kind: PlaceholderSyntaxKind,
    range: Range<usize>,
}

/// The finite syntax-error taxonomy used by compiler diagnostics. It is exhaustive so that a new
/// kind forces each diagnostic mapping to decide how to present it.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum PlaceholderSyntaxKind {
    Unterminated,
    InvalidName(String),
    UnescapedClosingBrace,
}

impl PlaceholderSyntaxError {
    #[must_use]
    pub fn message(&self) -> &str {
        &self.message
    }

    #[must_use]
    pub fn kind(&self) -> &PlaceholderSyntaxKind {
        &self.kind
    }

    /// The bytes of the text at fault: the invalid name inside its braces, or the unmatched brace.
    #[must_use]
    pub fn range(&self) -> Range<usize> {
        self.range.clone()
    }
}

/// Extract Recite interpolation placeholders from localisable text.
pub fn extract_placeholder_names(source: &str) -> Result<BTreeSet<String>, PlaceholderSyntaxError> {
    placeholder_names_where(source, is_placeholder_name)
}

/// Extract placeholder names, with `is_name` deciding what a name is.
pub(crate) fn placeholder_names_where(
    source: &str,
    is_name: impl Fn(&str) -> bool,
) -> Result<BTreeSet<String>, PlaceholderSyntaxError> {
    let mut placeholders = BTreeSet::new();
    scan_placeholders(source, is_name, |_, name| {
        placeholders.insert(name.to_owned());
    })?;
    Ok(placeholders)
}

/// Extract placeholder names in source order, retaining repeated occurrences.
pub fn extract_placeholder_occurrences(
    source: &str,
) -> Result<Vec<String>, PlaceholderSyntaxError> {
    placeholder_occurrences_where(source, is_placeholder_name)
}

/// The bytes of the first placeholder called `name`, inside its braces.
#[must_use]
pub fn placeholder_name_range(source: &str, name: &str) -> Option<Range<usize>> {
    let mut first = None;
    scan_placeholders(source, is_placeholder_name, |range, found| {
        if found == name {
            first.get_or_insert(range);
        }
    })
    .ok()?;
    first
}

/// The placeholders of a line and its translations, which only have to match each other. The game's
/// runtime checks them too, so this leaves out the Unicode tables the full rule needs.
pub(crate) fn translated_placeholder_occurrences(
    source: &str,
) -> Result<Vec<String>, PlaceholderSyntaxError> {
    placeholder_occurrences_where(source, has_placeholder_shape)
}

fn placeholder_occurrences_where(
    source: &str,
    is_name: impl Fn(&str) -> bool,
) -> Result<Vec<String>, PlaceholderSyntaxError> {
    let mut occurrences = Vec::new();
    scan_placeholders(source, is_name, |_, name| occurrences.push(name.to_owned()))?;
    Ok(occurrences)
}

/// The text with every placeholder `renames` names given its new name, all at once, so two
/// placeholders can swap names. Escaped braces and all other text are kept byte for byte.
pub fn rename_placeholders<'a>(
    source: &'a str,
    renames: &BTreeMap<String, String>,
) -> Result<Cow<'a, str>, PlaceholderSyntaxError> {
    let mut renamed = Vec::new();
    scan_placeholders(source, is_placeholder_name, |name_range, name| {
        if let Some(new_name) = renames.get(name).filter(|new_name| *new_name != name) {
            renamed.push((name_range, new_name.as_str()));
        }
    })?;
    if renamed.is_empty() {
        return Ok(Cow::Borrowed(source));
    }
    let mut output = String::with_capacity(source.len());
    let mut copied = 0;
    for (range, new_name) in renamed {
        output.push_str(&source[copied..range.start]);
        output.push_str(new_name);
        copied = range.end;
    }
    output.push_str(&source[copied..]);
    Ok(Cow::Owned(output))
}

fn scan_placeholders(
    source: &str,
    is_name: impl Fn(&str) -> bool,
    found: impl FnMut(Range<usize>, &str),
) -> Result<(), PlaceholderSyntaxError> {
    visit_placeholders(source, is_name, found).map_err(|error| {
        let (kind, message) = match error.kind {
            ScanErrorKind::Unterminated => (
                PlaceholderSyntaxKind::Unterminated,
                "unterminated placeholder".into(),
            ),
            ScanErrorKind::InvalidName(name) => (
                PlaceholderSyntaxKind::InvalidName(name.to_owned()),
                format!("invalid placeholder name '{name}'"),
            ),
            ScanErrorKind::UnescapedClosingBrace => (
                PlaceholderSyntaxKind::UnescapedClosingBrace,
                "unescaped closing brace".into(),
            ),
        };
        PlaceholderSyntaxError {
            kind,
            message,
            range: error.range,
        }
    })
}

pub(crate) struct PlaceholderScanError<'a> {
    kind: ScanErrorKind<'a>,
    range: Range<usize>,
}

enum ScanErrorKind<'a> {
    Unterminated,
    InvalidName(&'a str),
    UnescapedClosingBrace,
}

/// Calls `found` with the borrowed name and its byte range inside the braces.
pub(crate) fn visit_placeholders<'a>(
    source: &'a str,
    is_name: impl Fn(&str) -> bool,
    mut found: impl FnMut(Range<usize>, &'a str),
) -> Result<(), PlaceholderScanError<'a>> {
    if memchr2(b'{', b'}', source.as_bytes()).is_none() {
        return Ok(());
    }
    let mut chars = source.char_indices().peekable();
    while let Some((index, character)) = chars.next() {
        match character {
            '\\' => {
                if escaped_literal(&source[index..]).is_some() {
                    chars.next();
                }
            }
            '{' => {
                let start = index + 1;
                let Some((end, _)) = chars.by_ref().find(|(_, inner)| *inner == '}') else {
                    return Err(PlaceholderScanError {
                        kind: ScanErrorKind::Unterminated,
                        range: index..start,
                    });
                };
                let name = &source[start..end];
                if !is_name(name) {
                    return Err(PlaceholderScanError {
                        kind: ScanErrorKind::InvalidName(name),
                        range: start..end,
                    });
                }
                found(start..end, name);
            }
            '}' => {
                return Err(PlaceholderScanError {
                    kind: ScanErrorKind::UnescapedClosingBrace,
                    range: index..index + 1,
                });
            }
            _ => {}
        }
    }
    Ok(())
}

/// The brace or bracket immediately after a backslash at the start of `text`.
#[must_use]
pub fn escaped_literal(text: &str) -> Option<char> {
    let literal = text.strip_prefix('\\')?.chars().next()?;
    matches!(literal, '{' | '}' | '[' | ']').then_some(literal)
}

/// Decode escaped literal braces for runtime use while preserving other text.
pub fn decode_interpolation_text(source: &str) -> String {
    decode_interpolation_text_borrowed(source).into_owned()
}

fn decode_interpolation_text_borrowed(source: &str) -> Cow<'_, str> {
    decode_text_escapes(source, |literal| matches!(literal, '{' | '}'))
}

fn decode_text_escapes(source: &str, should_decode: impl Fn(char) -> bool) -> Cow<'_, str> {
    let mut output = String::new();
    let mut copied = 0;
    let mut from = 0;
    while let Some(found) = memchr(b'\\', &source.as_bytes()[from..]) {
        let backslash = from + found;
        from = backslash + 1;
        if escaped_literal(&source[backslash..]).is_some_and(&should_decode) {
            output.push_str(&source[copied..backslash]);
            copied = from;
            from += 1;
        }
    }
    if copied == 0 {
        return Cow::Borrowed(source);
    }
    output.push_str(&source[copied..]);
    Cow::Owned(output)
}

/// Accept the rendered source forms written by earlier compilers as well as the current form.
pub(crate) fn is_decoded_from(decoded: &str, source: &str) -> bool {
    decode_interpolation_text_borrowed(source) == decoded
        || decode_text_escapes(source, |_| true) == decoded
        || decode_legacy_braces(source) == decoded
}

/// Older compilers read consecutive backslashes as a pair before looking for a brace escape.
fn decode_legacy_braces(source: &str) -> String {
    let mut output = String::with_capacity(source.len());
    let mut chars = source.chars();
    while let Some(character) = chars.next() {
        if character != '\\' {
            output.push(character);
            continue;
        }
        match chars.next() {
            Some(brace @ ('{' | '}')) => output.push(brace),
            next => {
                output.push(character);
                output.extend(next);
            }
        }
    }
    output
}
