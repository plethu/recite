//! What an editor can show beside a document's text: the names the schema declares, so an editor
//! without Recite's grammar can colour them, and facts the text leaves implicit.

mod highlights;
mod hints;

use std::ops::RangeInclusive;

use recite_core::{DocumentKey, SourcePosition, ast::SourceFile};

use crate::authoring::AuthoringQuery;

/// What a highlighted stretch of source names.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub enum HighlightKind {
    /// A speaker the schema declares.
    Speaker,
    /// A condition the schema declares.
    Condition,
    /// An effect the schema declares.
    Effect,
    /// A variant of the enum the schema expects at that point.
    EnumVariant,
    /// A line's or choice's stable `@id`.
    StableId,
}

/// One stretch of a single source line and what it names.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub struct Highlight {
    pub kind: HighlightKind,
    pub start: SourcePosition,
    /// Inclusive, as in [`recite_core::SourceSpan`].
    pub end: SourcePosition,
}

/// A fact about a document that its text leaves implicit, at the point an editor shows it.
#[derive(Clone, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub enum EditorHint {
    /// A line that names no speaker takes its block's, shown right after the line's `>`.
    InheritedSpeaker { at: SourcePosition, speaker: String },
    /// How many targets in the project divert to a block, shown at the end of its header.
    IncomingLinks { at: SourcePosition, count: usize },
}

impl AuthoringQuery<'_> {
    /// The highlights in a document, in source order. Without a schema, only stable IDs.
    #[must_use]
    pub fn highlights(&self, key: &DocumentKey) -> Vec<Highlight> {
        self.lowered(key).map_or_else(Vec::new, |file| {
            highlights::find(&file, self.schema.as_deref())
        })
    }

    /// The hints for the blocks and lines whose headers start within `lines` (one-based,
    /// inclusive), in source order.
    #[must_use]
    pub fn editor_hints(&self, key: &DocumentKey, lines: RangeInclusive<u32>) -> Vec<EditorHint> {
        let (Some(document), Some(file)) = (self.document(key), self.lowered(key)) else {
            return Vec::new();
        };
        let incoming = self.incoming_links(key);
        hints::find(&file, document.source_index(), incoming.as_ref(), &lines)
    }

    /// The document lowered again from its text, since the summary keeps no syntax tree.
    pub(in crate::authoring) fn lowered(&self, key: &DocumentKey) -> Option<SourceFile> {
        let document = self.document(key)?;
        self.checkpoint().ok()?;
        Some(recite_parser::lower_source_file(key.as_str(), document.source_text()).source_file)
    }
}
