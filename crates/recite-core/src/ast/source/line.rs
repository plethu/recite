use std::ops::Range;

use crate::source_location::span_for_byte_range;
use crate::{LineId, SourceExtent, SourceId, SourcePosition, SourceSpan, SpeakerId, StableId};

use crate::schema::ProjectSchema;

use super::{InterpolationBinding, LineInterpolation, SourceMetadata, Statement};

/// Localisable source text with its own span.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SourceText {
    pub text: String,
    pub span: SourceSpan,
}

impl SourceText {
    #[must_use]
    pub fn new(text: impl Into<String>, span: SourceSpan) -> Self {
        Self {
            text: text.into(),
            span,
        }
    }

    /// Where a byte range of the text sits in its file. Every body line of a statement has the
    /// first one's indentation.
    #[must_use]
    pub fn span_of(&self, range: Range<usize>) -> SourceSpan {
        let first = self.span.start;
        let in_file = |position: SourcePosition| {
            SourcePosition::from_zero_based(
                (first.line() + position.line()) as usize - 2,
                (first.column() + position.column()) as usize - 2,
            )
        };
        let mut span = span_for_byte_range(&self.span.file, &self.text, range);
        span.start = in_file(span.start);
        span.end = span.end.map(in_file);
        span
    }
}

/// A localisable dialogue line. Missing IDs are represented for later
/// compiler/LSP validation.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct Line {
    pub source_id: SourceId,
    pub source_id_span: Option<SourceSpan>,
    /// Point after the last header field other than the stable ID. Tooling
    /// inserts new fields, or a missing ` @id`, here.
    pub header_fields_end: Option<SourceSpan>,
    pub id: Option<LineId>,
    pub speaker: Option<SpeakerId>,
    /// Where the `speaker=` value sits on the header, in this line's file, for diagnostics.
    pub speaker_extent: Option<SourceExtent>,
    pub source_text: SourceText,
    /// Optional second source form selected by gettext plural rules.
    pub plural_source_text: Option<SourceText>,
    pub interpolation: LineInterpolation,
    pub metadata: SourceMetadata,
    pub statements: Vec<Statement>,
    pub span: SourceSpan,
}

impl Line {
    #[must_use]
    pub fn new(id: Option<LineId>, source_text: SourceText, span: SourceSpan) -> Self {
        Self {
            source_id: id
                .as_ref()
                .and_then(|id| StableId::new(id.as_str()).ok())
                .map_or(SourceId::Missing, SourceId::Frozen),
            source_id_span: None,
            header_fields_end: None,
            id,
            speaker: None,
            speaker_extent: None,
            source_text,
            plural_source_text: None,
            interpolation: LineInterpolation::default(),
            metadata: SourceMetadata::new(),
            statements: Vec::new(),
            span,
        }
    }

    #[must_use]
    pub fn with_source_id(mut self, source_id: SourceId) -> Self {
        self.id = source_id.canonical_line_id();
        self.source_id = source_id;
        self
    }

    #[must_use]
    pub fn with_source_id_spans(
        mut self,
        source_id_span: Option<SourceSpan>,
        header_fields_end: SourceSpan,
    ) -> Self {
        self.source_id_span = source_id_span;
        self.header_fields_end = Some(header_fields_end);
        self
    }

    #[must_use]
    pub fn with_plural_source_text(mut self, source_text: SourceText) -> Self {
        self.plural_source_text = Some(source_text);
        self
    }

    #[must_use]
    pub fn with_speaker_extent(mut self, extent: SourceExtent) -> Self {
        self.speaker_extent = Some(extent);
        self
    }

    #[must_use]
    pub fn with_speaker(mut self, speaker: SpeakerId) -> Self {
        self.speaker = Some(speaker);
        self
    }

    #[must_use]
    pub fn with_metadata(mut self, metadata: SourceMetadata) -> Self {
        self.metadata = metadata;
        self
    }

    #[must_use]
    pub fn with_interpolation(mut self, interpolation: LineInterpolation) -> Self {
        self.interpolation = interpolation;
        self
    }

    /// The bindings both forms' placeholders read; see [`LineInterpolation::bindings`].
    #[must_use]
    pub fn interpolation_bindings(
        &self,
        schema: Option<&ProjectSchema>,
    ) -> Vec<InterpolationBinding> {
        let mut texts = vec![self.source_text.text.as_str()];
        texts.extend(
            self.plural_source_text
                .as_ref()
                .map(|text| text.text.as_str()),
        );
        self.interpolation.bindings(&texts, schema)
    }

    #[must_use]
    pub fn with_statements(mut self, statements: Vec<Statement>) -> Self {
        self.statements = statements;
        self
    }
}
