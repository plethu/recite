//! Protocol text advances independently of cancellable analysis. Normalize each
//! accepted transaction before queueing so coalescing never drops a dependency.
use super::updates::Update;
use crate::position::{PositionEncoding, byte_offset};
use lsp_types::{Position, TextDocumentContentChangeEvent, Uri};
use std::collections::BTreeMap;

struct Document {
    version: i32,
    text: String,
}

/// The open documents' text as the client last sent it, edited in the agreed position encoding.
pub(super) struct Documents {
    documents: BTreeMap<Uri, Document>,
    encoding: PositionEncoding,
}

impl Documents {
    pub(super) fn new(encoding: PositionEncoding) -> Self {
        Self {
            documents: BTreeMap::new(),
            encoding,
        }
    }

    /// Rejected transactions change neither text nor version and must not
    /// invalidate outstanding requests. Analysis only receives full snapshots.
    pub(super) fn accept(&mut self, update: &mut Update) -> bool {
        match update {
            Update::Open(p) => {
                if self.documents.contains_key(&p.text_document.uri) {
                    return false;
                }
                self.documents.insert(
                    p.text_document.uri.clone(),
                    Document {
                        version: p.text_document.version,
                        text: p.text_document.text.clone(),
                    },
                );
            }
            Update::Change(p) => {
                let Some(document) = self.documents.get_mut(&p.text_document.uri) else {
                    return false;
                };
                if p.text_document.version <= document.version {
                    return false;
                }
                let Some(text) = apply_changes(&document.text, &p.content_changes, self.encoding)
                else {
                    return false;
                };
                document.text.clone_from(&text);
                document.version = p.text_document.version;
                p.content_changes = vec![TextDocumentContentChangeEvent {
                    range: None,
                    range_length: None,
                    text,
                }];
            }
            Update::Close(p) => return self.documents.remove(&p.text_document.uri).is_some(),
            _ => {}
        }
        true
    }
}

fn apply_changes(
    original: &str,
    changes: &[TextDocumentContentChangeEvent],
    encoding: PositionEncoding,
) -> Option<String> {
    let (first, rest) = changes.split_first()?;
    // Full replacements need not copy the previous document first.
    let mut text = if first.range.is_none() {
        if first.range_length.is_some() {
            return None;
        }
        first.text.clone()
    } else {
        let mut text = original.to_owned();
        apply_change(&mut text, first, encoding)?;
        text
    };
    for change in rest {
        apply_change(&mut text, change, encoding)?;
    }
    Some(text)
}

fn apply_change(
    text: &mut String,
    change: &TextDocumentContentChangeEvent,
    encoding: PositionEncoding,
) -> Option<()> {
    if let Some(range) = change.range {
        if range.start > range.end {
            return None;
        }
        let start = byte_offset(text, range.start, encoding)?;
        // Resolve the end from the already located start, avoiding a second
        // scan of the unchanged prefix for the usual small ranged edit.
        let relative_end = Position::new(
            range.end.line - range.start.line,
            if range.end.line == range.start.line {
                range.end.character - range.start.character
            } else {
                range.end.character
            },
        );
        let end = start + byte_offset(&text[start..], relative_end, encoding)?;
        if let Some(length) = change.range_length
            && length != encoding.len(&text[start..end])
        {
            return None;
        }
        text.replace_range(start..end, &change.text);
    } else {
        if change.range_length.is_some() {
            return None;
        }
        text.clone_from(&change.text);
    }
    Some(())
}

#[cfg(test)]
mod tests;
