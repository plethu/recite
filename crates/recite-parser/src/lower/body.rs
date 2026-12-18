use recite_core::ast::Statement;

use crate::body::{BodyBoundary, BodyCursor, BodyStep};
use crate::diagnostics::{
    expected_statement_or_prose, misplaced_plural_form, prose_after_nested_statement,
};
use crate::layout::{ClassifiedLine, classify_line};
use crate::source::{span_for_line, span_for_text};

use super::{LoweredProseBody, Lowerer, mark_all};

impl Lowerer<'_, '_> {
    pub(super) fn lower_prose_body(
        &mut self,
        header_index: usize,
        emit_mixed_indent: bool,
        allow_plural: bool,
    ) -> LoweredProseBody {
        let header = self.lines[header_index];
        let header_indent = header.indent_len();
        let mut text_start_line = header.number;
        let mut text_start_column = header_indent + 3;
        let mut text_lines = Vec::new();
        let mut statements = Vec::new();
        let mut saw_statement = false;
        let mut plural_text = None;
        let mut plural_text_span = None;
        let mut blank_after_text = false;
        let mut cursor = BodyCursor::new(&self.lines, header_index, BodyBoundary::HeaderIndent);

        while cursor.index() < self.lines.len() {
            let line = self.lines[cursor.index()];
            // The syntax scan checks a line's body only up to its first nested statement.
            let emit = emit_mixed_indent || saw_statement;
            let index = match cursor.step(self.path, line, emit, self.diagnostics) {
                BodyStep::Content { index } => index,
                BodyStep::Boundary => break,
                BodyStep::Blank => {
                    if !text_lines.is_empty() && !saw_statement {
                        text_lines.push("");
                        blank_after_text = true;
                    }
                    continue;
                }
                BodyStep::MixedIndent => {
                    mark_all(self.recovery);
                    continue;
                }
            };

            let trimmed = line.trimmed_content();
            let indent = line.indent_len();

            if allow_plural && trimmed.starts_with('|') && !saw_statement {
                if plural_text.is_some() || text_lines.len() != 1 || blank_after_text {
                    self.reject_misplaced_plural_form(line.number, indent);
                    cursor.advance();
                    continue;
                }
                let continuation = trimmed.strip_prefix('|').unwrap_or_default();
                let content = continuation.trim_prefix([' ', '\t']);
                let content_column = indent + 2 + continuation.len() - content.len();
                plural_text = Some(content.to_owned());
                plural_text_span = Some(span_for_text(
                    self.path,
                    line.number,
                    content_column,
                    content,
                ));
                cursor.advance();
                continue;
            }

            if matches!(classify_line(line), ClassifiedLine::Statement(_)) {
                trim_trailing_blank_lines(&mut text_lines);
                saw_statement = true;
                let (statement, next_index) = self.lower_statement(index);
                if let Some(statement) = statement {
                    self.reserve_single_statement(&mut statements, &cursor, next_index);
                    statements.push(statement);
                }
                cursor.set_index(next_index);
                continue;
            }

            if saw_statement {
                mark_all(self.recovery);
                self.diagnostics
                    .push(prose_after_nested_statement(span_for_line(
                        self.path,
                        line.number,
                        indent + 1,
                    )));
                cursor.advance();
                continue;
            }

            if plural_text.is_some() {
                self.reject_misplaced_plural_form(line.number, indent);
                cursor.advance();
                continue;
            }

            if text_lines.is_empty() {
                text_start_line = line.number;
                text_start_column = indent + 1;
            }
            text_lines.push(trimmed);
            cursor.advance();
        }

        trim_trailing_blank_lines(&mut text_lines);

        LoweredProseBody {
            text: text_lines.join("\n"),
            text_span: span_for_line(self.path, text_start_line, text_start_column),
            plural_text,
            plural_text_span,
            statements,
            next_index: cursor.index(),
        }
    }

    fn reject_misplaced_plural_form(&mut self, line_number: u32, indent: usize) {
        mark_all(self.recovery);
        self.diagnostics.push(misplaced_plural_form(span_for_line(
            self.path,
            line_number,
            indent + 1,
        )));
    }

    pub(super) fn lower_statement_body(&mut self, header_index: usize) -> (Vec<Statement>, usize) {
        let mut statements = Vec::new();
        let mut cursor = BodyCursor::new(&self.lines, header_index, BodyBoundary::HeaderIndent);

        while cursor.index() < self.lines.len() {
            let line = self.lines[cursor.index()];
            let index = match cursor.step(self.path, line, true, self.diagnostics) {
                BodyStep::Content { index } => index,
                BodyStep::Boundary => break,
                BodyStep::Blank => continue,
                BodyStep::MixedIndent => {
                    mark_all(self.recovery);
                    continue;
                }
            };

            if !matches!(classify_line(line), ClassifiedLine::Statement(_)) {
                mark_all(self.recovery);
                self.diagnostics
                    .push(expected_statement_or_prose(span_for_line(
                        self.path,
                        line.number,
                        line.indent_len() + 1,
                    )));
                cursor.advance();
                continue;
            }

            let (statement, next_index) = self.lower_statement(index);
            if let Some(statement) = statement {
                self.reserve_single_statement(&mut statements, &cursor, next_index);
                statements.push(statement);
            }
            cursor.set_index(next_index);
        }

        (statements, cursor.index())
    }
}

fn trim_trailing_blank_lines(lines: &mut Vec<&str>) {
    while lines.last().is_some_and(|line| line.is_empty()) {
        lines.pop();
    }
}
