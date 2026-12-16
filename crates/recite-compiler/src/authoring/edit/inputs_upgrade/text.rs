//! The header and body rewrites that move one `bind=` statement to inputs.

use std::collections::BTreeMap;

use recite_core::ast::{InterpolationBinding, PLURAL_COUNT_BINDING, SourceText};
use recite_core::{DocumentKey, SourceExtent, SourcePosition, rename_placeholders, source_lines};

use super::super::{AuthoringEditError, SourceEdit, SourceRange};

/// Removes each `bind=` field with the spaces after it, except a plural line's count, which becomes
/// `plural=` with the count's input. A valid header ends with its `@id`, so every field is followed
/// by spaces.
pub(super) fn header_edits(
    document: &DocumentKey,
    source: &str,
    fields: &[SourceExtent],
    bindings: &[InterpolationBinding],
    plural_input: Option<&str>,
) -> Result<Vec<SourceEdit>, AuthoringEditError> {
    let unmappable = || AuthoringEditError::UnmappableRange {
        document: document.clone(),
    };
    // A statement that validates has one binding per field, in order.
    if fields.len() != bindings.len() {
        return Err(unmappable());
    }
    let mut edits = Vec::with_capacity(fields.len());
    for (field, binding) in fields.iter().zip(bindings) {
        let end = field.end.ok_or_else(unmappable)?;
        let line = field.start.line();
        if end.line() != line {
            return Err(unmappable());
        }
        let mut end_column = end.column() + 1;
        let replacement = if plural_input.is_some() && binding.name == PLURAL_COUNT_BINDING {
            format!("{}={}", recite_core::lexical::PLURAL_FIELD, binding.value)
        } else {
            let content = line_content(source, line).ok_or_else(unmappable)?;
            let following_spaces = content
                .chars()
                .skip(usize::try_from(end.column()).map_err(|_| unmappable())?)
                .take_while(|character| matches!(character, ' ' | '\t'))
                .count();
            end_column += u32::try_from(following_spaces).map_err(|_| unmappable())?;
            String::new()
        };
        edits.push(SourceEdit::new(
            document.clone(),
            range(line, field.start.column(), end_column).ok_or_else(unmappable)?,
            replacement,
        ));
    }
    Ok(edits)
}

/// Gives each placeholder the name of the value it reads, on every physical line of each text.
pub(super) fn body_edits(
    document: &DocumentKey,
    source: &str,
    texts: &[&SourceText],
    renames: &BTreeMap<String, String>,
) -> Result<Vec<SourceEdit>, AuthoringEditError> {
    let unmappable = || AuthoringEditError::UnmappableRange {
        document: document.clone(),
    };
    let mut edits = Vec::new();
    if renames.is_empty() {
        return Ok(edits);
    }
    for text in texts {
        let first = text.span.start;
        let lines = u32::try_from(text.text.split('\n').count()).map_err(|_| unmappable())?;
        for offset in 0..lines {
            let line = first.line() + offset;
            let column = if offset == 0 { first.column() } else { 1 };
            let content = line_content(source, line).ok_or_else(unmappable)?;
            let skipped = usize::try_from(column - 1).map_err(|_| unmappable())?;
            let start = content
                .char_indices()
                .nth(skipped)
                .map_or(content.len(), |(index, _)| index);
            let body = &content[start..];
            let renamed = rename_placeholders(body, renames).map_err(|_| unmappable())?;
            if renamed == body {
                continue;
            }
            let end_column =
                u32::try_from(content.chars().count() + 1).map_err(|_| unmappable())?;
            edits.push(SourceEdit::new(
                document.clone(),
                range(line, column, end_column).ok_or_else(unmappable)?,
                renamed,
            ));
        }
    }
    Ok(edits)
}

fn line_content(source: &str, line: u32) -> Option<&str> {
    let index = usize::try_from(line.checked_sub(1)?).ok()?;
    source_lines(source).nth(index).map(|(content, _)| content)
}

fn range(line: u32, start: u32, end: u32) -> Option<SourceRange> {
    Some(SourceRange::new(
        SourcePosition::new(line, start).ok()?,
        SourcePosition::new(line, end).ok()?,
    ))
}
