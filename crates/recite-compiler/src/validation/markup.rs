use recite_core::markup::{MarkupValidationIssue, undeclared_markup};
use recite_core::{DiagnosticSeverity, SourcePosition, SourceSpan, ast::SourceText};

use super::lookalike::Lookalikes;
use super::state::Validator;
use crate::diagnostics;

impl<'a> Validator<'a> {
    pub(crate) fn validate_markup(&mut self, source_text: &'a SourceText) {
        let Some(schema) = self.schema.loaded() else {
            return;
        };

        if !source_text.text.contains('[') {
            return;
        }
        let declared = schema.markup.keys().map(String::as_str);

        for issue in recite_core::markup::validate_markup(&source_text.text, schema) {
            match issue {
                MarkupValidationIssue::UnknownTag { tag, span } => {
                    self.diagnostics.push(diagnostics::unknown_markup_tag(
                        &tag,
                        DiagnosticSeverity::Error,
                        span_for_range(source_text, &span),
                        declared.clone(),
                    ));
                }
                MarkupValidationIssue::UnbalancedTag {
                    tag,
                    span,
                    kind,
                    related_opening,
                } => {
                    self.diagnostics.push(diagnostics::unbalanced_markup_tag(
                        &tag,
                        span_for_range(source_text, &span),
                        kind,
                        related_opening
                            .as_ref()
                            .map(|opening| span_for_range(source_text, opening)),
                    ));
                }
                MarkupValidationIssue::MissingClosingTag { tag, span } => {
                    self.diagnostics
                        .push(diagnostics::missing_markup_closing_tag(
                            &tag,
                            span_for_range(source_text, &span),
                        ));
                }
                MarkupValidationIssue::InvalidNesting {
                    parent,
                    child,
                    child_span,
                    parent_span,
                } => {
                    self.diagnostics.push(diagnostics::invalid_markup_nesting(
                        &parent,
                        &child,
                        span_for_range(source_text, &child_span),
                        span_for_range(source_text, &parent_span),
                    ));
                }
            }
        }

        for brackets in undeclared_markup(&source_text.text, schema) {
            let span = span_for_range(source_text, &brackets.span);
            let looks_declared = self
                .markup_lookalikes
                .get_or_init(|| Lookalikes::new(declared.clone()))
                .find(&brackets.name, declared.clone())
                .is_some();
            if looks_declared {
                self.diagnostics.push(diagnostics::unknown_markup_tag(
                    &brackets.name,
                    DiagnosticSeverity::Warning,
                    span,
                    declared.clone(),
                ));
            } else if brackets.opens_pair {
                self.diagnostics
                    .push(diagnostics::undeclared_markup_pair(&brackets.name, span));
            }
        }
    }
}

fn span_for_range(source_text: &SourceText, range: &std::ops::Range<usize>) -> SourceSpan {
    span_for_offset(source_text, range.start, range.end - range.start)
}

fn span_for_offset(source_text: &SourceText, offset: usize, len: usize) -> SourceSpan {
    let start = position_for_offset(source_text, offset);
    let end = (len > 0).then(|| position_for_offset(source_text, offset + len));
    SourceSpan::new(source_text.span.file.clone(), start, end)
}

fn position_for_offset(source_text: &SourceText, offset: usize) -> SourcePosition {
    // `SourcePosition` lines and columns are at least 1, so these zero-based starts cannot wrap.
    let first_column = source_text.span.start.column() as usize - 1;
    let mut line = source_text.span.start.line() as usize - 1;
    let mut column = first_column;
    for ch in source_text.text[..offset].chars() {
        if ch == '\n' {
            line += 1;
            column = first_column;
        } else {
            column += 1;
        }
    }
    SourcePosition::from_zero_based(line, column)
}
