use recite_core::lexical::{BIND_FIELD, PLURAL_FIELD, SPEAKER_FIELD, is_name_continue};
use recite_core::{
    DocumentKey, SourceLineIndex, SourcePosition, SourceSpan, schema::MetadataTarget,
};

use super::super::snapshot::DocumentSnapshot;
use super::types::{BlockTarget, ClauseKind};

mod call;
mod position;
mod site;
pub(super) use call::OpenCall;
use position::{assignment_span, byte_at_column, line_at, span, token_span};

#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) enum Site {
    Blocks {
        target: BlockTarget,
        token: SourceSpan,
    },
    Speakers(SourceSpan),
    MetadataKey {
        span: SourceSpan,
        target: MetadataTarget,
    },
    MetadataValue {
        key: String,
        value: String,
        token: SourceSpan,
        target: MetadataTarget,
    },
    Conditions {
        span: SourceSpan,
        clause: Option<(ClauseKind, SourceSpan)>,
    },
    Effects(SourceSpan),
    /// Inside a call's parentheses, where an argument's name can go.
    ArgumentName {
        span: SourceSpan,
        call: OpenCall,
        clause: Option<(ClauseKind, SourceSpan)>,
    },
    /// After an argument's name, where only its value can go.
    ArgumentValue {
        span: SourceSpan,
        clause: Option<(ClauseKind, SourceSpan)>,
    },
    AvailabilityReasons {
        value: String,
        token: SourceSpan,
    },
    Inputs {
        token: SourceSpan,
        slot: InputSlot,
    },
    /// After a `[` in prose, where a tag's name goes.
    Markup {
        token: SourceSpan,
        closes: bool,
    },
}

/// Where an input's name is written.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum InputSlot {
    /// A `{placeholder}` in prose, which shows any input.
    Placeholder,
    /// A line's `plural=`, which picks the form by a whole number.
    PluralCount,
}

pub(super) fn at(document: &DocumentSnapshot, position: SourcePosition) -> Option<Site> {
    let key = document.key();
    let index = document.source_index();
    let source = line_at(index, position.line())?;
    let line = source.text;
    let cursor = byte_at_column(line, position.column());
    let prefix = &line[..cursor];
    let trimmed = prefix.trim_start();
    let trim_offset = prefix.len() - trimmed.len();
    let line_trimmed = line.trim_start_matches([' ', '\t']);
    let line_trim_offset = line.len() - line_trimmed.len();

    if let Some(start) = recite_parser::open_placeholder(line, cursor) {
        let lines_above = (1..position.line())
            .rev()
            .filter_map(|number| line_at(index, number))
            .map(|line| line.text);
        // A `bind=` header names its own placeholders, which the schema's inputs would not match.
        if recite_parser::body_header(lines_above).is_some_and(|header| {
            recite_parser::metadata_assignments(header)
                .iter()
                .any(|assignment| assignment.key == BIND_FIELD)
        }) {
            return None;
        }
        return Some(Site::Inputs {
            token: span(key, source, start, cursor),
            slot: InputSlot::Placeholder,
        });
    }
    if let Some(tag) = recite_parser::open_tag(line, cursor) {
        return Some(Site::Markup {
            token: span(key, source, tag.name_start, cursor),
            closes: tag.closes,
        });
    }
    if trimmed.starts_with("->") {
        let mut start = trim_offset + 2;
        // Only whitespace before the cursor: right after `->` the target starts there.
        while prefix
            .get(start..)?
            .chars()
            .next()
            .is_some_and(char::is_whitespace)
        {
            start += line[start..].chars().next()?.len_utf8();
        }
        let token = span(key, source, start, cursor);
        let raw = line.get(start..cursor)?.trim();
        let target = match raw.rsplit_once("::") {
            Some((file, _)) => match DocumentKey::new(file.to_owned()) {
                Ok(file) => BlockTarget::Qualified(file),
                Err(_) => BlockTarget::InvalidQualified {
                    target: file.to_owned(),
                },
            },
            None => BlockTarget::Local,
        };
        return Some(Site::Blocks { target, token });
    }
    if trimmed.starts_with('?')
        && let Some(assignment) = assignment_covering(line, cursor)
    {
        if assignment.key == "requires" {
            let clause = assignment_span(key, source, assignment);
            let clause = Some((ClauseKind::Requires, clause));
            let start = assignment.value_start;
            return argument_site(key, source, start, cursor, clause.clone()).or_else(|| {
                Some(Site::Conditions {
                    span: token_span(key, source, start, cursor),
                    clause,
                })
            });
        }
        if assignment.key == "reason" {
            return Some(Site::AvailabilityReasons {
                value: assignment.value.to_owned(),
                token: span(key, source, assignment.value_start, assignment.end),
            });
        }
    }
    if let Some(marker) = recite_parser::condition_marker(line_trimmed) {
        let marker_start = line_trim_offset;
        let marker_end = marker_start + marker.text().len();
        let rest = &line_trimmed[marker.text().len()..];
        let whitespace_len = rest.len() - rest.trim_start_matches(char::is_whitespace).len();
        let start = marker_end + whitespace_len;
        let clause = (matches!(marker, recite_parser::ConditionMarker::If)
            && marker_start <= cursor
            && cursor < marker_end)
            .then(|| (ClauseKind::If, span(key, source, marker_start, marker_end)));
        return argument_site(key, source, start, cursor, clause.clone()).or_else(|| {
            Some(Site::Conditions {
                span: token_span(key, source, start, cursor),
                clause,
            })
        });
    }
    if trimmed.starts_with("!") {
        let start = trim_offset + 1;
        return argument_site(key, source, start, cursor, None)
            .or_else(|| Some(Site::Effects(token_span(key, source, start, cursor))));
    }
    if let Some(assignment) = assignment_at(line, cursor) {
        let token_start = assignment.value_start;
        let token = span(key, source, token_start, cursor);
        if assignment.key == SPEAKER_FIELD && !trimmed.starts_with('?') {
            return Some(Site::Speakers(token));
        }
        // Keep suggesting count inputs for an unfinished header, unless the parser
        // has already identified this field as game metadata.
        if assignment.key == PLURAL_FIELD
            && trimmed.starts_with('>')
            && !document.summary().metadata().iter().any(|field| {
                field.key() == PLURAL_FIELD
                    && field
                        .key_span()
                        .is_some_and(|span| span.start.line() == position.line())
            })
        {
            return Some(Site::Inputs {
                token,
                slot: InputSlot::PluralCount,
            });
        }
        return Some(Site::MetadataValue {
            key: assignment.key.to_owned(),
            value: assignment.value.to_owned(),
            token,
            target: metadata_target(trimmed),
        });
    }
    let token = prefix.split_whitespace().last().unwrap_or_default();
    let token_start = cursor.saturating_sub(token.len());
    // Block headers name the block before any metadata; line and choice
    // headers start metadata straight after the marker.
    let first_metadata_token = if trimmed.starts_with(['>', '?']) {
        2
    } else {
        3
    };
    if !(token.is_empty()
        || token.contains('=')
        || recite_core::SourceId::is_field(token)
        || (trimmed.starts_with("::") && "default".starts_with(token)))
        && matches!(trimmed.as_bytes().first(), Some(b':' | b'>' | b'?'))
        && prefix.split_whitespace().count() >= first_metadata_token
    {
        return Some(Site::MetadataKey {
            span: span(key, source, token_start, cursor),
            target: metadata_target(trimmed),
        });
    }
    None
}

/// The argument being written when the cursor is inside a call that starts after `start`.
fn argument_site(
    key: &DocumentKey,
    source: position::Line<'_>,
    start: usize,
    cursor: usize,
    clause: Option<(ClauseKind, SourceSpan)>,
) -> Option<Site> {
    let argument =
        call::open_argument(source.text.get(start..cursor)?, source.text.get(cursor..)?)?;
    let span = token_span(key, source, start, cursor);
    Some(match argument {
        call::OpenArgument::Name(call) => Site::ArgumentName { span, call, clause },
        call::OpenArgument::Value => Site::ArgumentValue { span, clause },
    })
}

fn assignment_at(line: &str, cursor: usize) -> Option<recite_parser::MetadataAssignment<'_>> {
    recite_parser::metadata_assignment_at(line, cursor)
}

fn assignment_covering(line: &str, cursor: usize) -> Option<recite_parser::MetadataAssignment<'_>> {
    recite_parser::metadata_assignments(line)
        .into_iter()
        .find(|assignment| {
            let key_start = assignment
                .value_start
                .saturating_sub(assignment.key.len() + 1);
            key_start <= cursor && cursor <= assignment.end
        })
}

fn metadata_target(line: &str) -> MetadataTarget {
    match line.as_bytes().first() {
        Some(b':') => MetadataTarget::Block,
        Some(b'?') => MetadataTarget::Choice,
        _ => MetadataTarget::Line,
    }
}

pub(super) fn token_at(
    key: &DocumentKey,
    index: &SourceLineIndex,
    position: SourcePosition,
) -> Option<(String, SourceSpan)> {
    let source = line_at(index, position.line())?;
    let line = source.text;
    let cursor = byte_at_column(line, position.column());
    let mut start = cursor;
    while start > 0 {
        let (index, character) = line[..start].char_indices().next_back()?;
        if !is_name_continue(character) {
            break;
        }
        start = index;
    }
    let mut end = cursor;
    while let Some(character) = line.get(end..)?.chars().next() {
        if !is_name_continue(character) {
            break;
        }
        end += character.len_utf8();
    }
    if start == end {
        return None;
    }
    Some((line[start..end].to_owned(), span(key, source, start, end)))
}
