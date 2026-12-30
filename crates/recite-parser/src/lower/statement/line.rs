use recite_core::ast::{Line, SourceText};

use crate::markers::StatementMarker;
use crate::source::span_for_line;

use super::super::{Lowerer, header_fields, split_source_id};

impl Lowerer<'_, '_> {
    pub(super) fn lower_line(&mut self, line_index: usize) -> (Line, usize) {
        let header = self.lines[line_index];
        let indent = header.indent_len();
        let trimmed = header.trimmed_content();
        let base_column = indent + 1;
        let line_span = span_for_line(self.path, header.number, base_column);
        let fields = header_fields(trimmed, StatementMarker::Line, header, base_column);
        let (id, fields) = split_source_id(self.path, header, StatementMarker::Line, &fields);

        let diagnostics_before_body = self.diagnostics.len();
        let body = self.lower_prose_body(line_index, false, true);
        let diagnostics_after_body = self.diagnostics.len();
        let (speaker, metadata, interpolation) =
            self.lower_speaker_metadata(&fields, body.plural_text.is_some());
        // Keep header diagnostics ahead of any diagnostics from the body.
        let header_diagnostics = self.diagnostics.len() - diagnostics_after_body;
        self.diagnostics[diagnostics_before_body..].rotate_right(header_diagnostics);
        let mut line = Line::new(None, SourceText::new(body.text, body.text_span), line_span)
            .with_source_id(id.source_id)
            .with_source_id_spans(id.span, id.fields_end)
            .with_metadata(metadata)
            .with_interpolation(interpolation)
            .with_statements(body.statements);
        if let (Some(text), Some(span)) = (body.plural_text, body.plural_text_span) {
            line = line.with_plural_source_text(SourceText::new(text, span));
        }
        if let Some((speaker, span)) = speaker {
            line = line.with_speaker(speaker).with_speaker_extent(span);
        }

        (line, body.next_index)
    }
}
