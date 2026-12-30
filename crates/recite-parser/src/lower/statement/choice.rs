use recite_core::{
    AvailabilityReasonId, SourceRecoveryClass, SourceSpan,
    ast::{
        Choice, ChoiceAvailabilityReasonOverride, ChoiceAvailabilityRequirement, ChoiceTarget,
        ChoiceVisibility, ConditionExpression, SourceText, Statement,
    },
};

use crate::condition::{ParseError, parse_condition_expression, parse_grouped_condition};
use crate::diagnostics::{malformed_condition, malformed_header, trailing_choice_if};
use crate::header::{HeaderField, HeaderKeyValue};
use crate::markers::StatementMarker;
use crate::source::span_for_line;

use super::super::{Lowerer, header_fields, split_source_id};
use super::choice_reason::{parse_reason_override_value, source_column};

impl Lowerer<'_, '_> {
    pub(super) fn lower_choice(&mut self, choice_index: usize) -> (Choice, usize) {
        let header = self.lines[choice_index];
        let indent = header.indent_len();
        let trimmed = header.trimmed_content();
        let base_column = indent + 1;
        let choice_span = span_for_line(self.path, header.number, base_column);
        let fields = header_fields(trimmed, StatementMarker::Choice, header, base_column);
        let (id, fields) = split_source_id(self.path, header, StatementMarker::Choice, &fields);
        let if_index = fields.iter().position(|field| field.text == "if");
        if let Some(if_index) = if_index {
            self.mark(SourceRecoveryClass::ConditionFunctions);
            super::super::mark_all(self.recovery);
            self.diagnostics
                .push(trailing_choice_if(fields[if_index].span(self.path)));
        }
        let choice_fields = &fields[..if_index.unwrap_or(fields.len())];

        let allow_otherwise = fields
            .iter()
            .all(|field| field.text == "otherwise" || field.text.contains('='));
        let ChoiceClauses {
            metadata_fields,
            visibility,
            availability_requirement,
            availability_reason_override,
        } = self.lower_choice_clauses(choice_fields, allow_otherwise);
        let (metadata, echo, interpolation) = self.lower_choice_metadata(&metadata_fields);
        let body = self.lower_prose_body(choice_index, true, false);
        let mut target = None;
        let mut statements = Vec::new();
        for statement in body.statements {
            match statement {
                Statement::Divert(divert) if target.is_none() => {
                    target = Some(ChoiceTarget::new(divert.target, divert.span));
                }
                statement => statements.push(statement),
            }
        }

        let mut choice = Choice::new(
            None,
            SourceText::new(body.text, body.text_span),
            choice_span,
        )
        .with_source_id(id.source_id)
        .with_source_id_spans(id.span, id.fields_end)
        .with_metadata(metadata)
        .with_interpolation(interpolation)
        .with_echo(echo)
        .with_visibility(visibility)
        .with_statements(statements);
        if let Some(requirement) = availability_requirement {
            choice = choice.with_availability_requirement(requirement);
        }
        if let Some(reason) = availability_reason_override {
            choice = choice.with_availability_reason_override(reason);
        }
        if let Some(target) = target {
            choice = choice.with_target(target);
        }

        (choice, body.next_index)
    }

    fn lower_choice_clauses<'a>(
        &mut self,
        fields: &[HeaderField<'a>],
        allow_otherwise: bool,
    ) -> ChoiceClauses<'a> {
        let mut clauses = ChoiceClauses::default();
        let (mut saw_show_if, mut saw_otherwise) = (false, false);
        let (mut saw_requires, mut saw_reason) = (false, false);

        for field in fields.iter().copied() {
            if allow_otherwise && field.text == "otherwise" {
                if saw_show_if || saw_otherwise {
                    self.reject_choice_field(field.span(self.path));
                }
                if clauses.visibility == ChoiceVisibility::Always {
                    clauses.visibility = ChoiceVisibility::Otherwise {
                        span: field.span(self.path),
                    };
                }
                saw_otherwise = true;
                continue;
            }
            let Some(kv) = field.key_value(self.path) else {
                clauses.metadata_fields.push(field);
                continue;
            };

            match kv.key {
                "show_if" if kv.value.starts_with('(') => {
                    if saw_show_if || saw_otherwise {
                        self.reject_choice_field(kv.key_span.clone());
                    }
                    if !saw_show_if
                        && let Some(condition) =
                            self.lower_choice_condition(&kv, parse_grouped_condition)
                        && clauses.visibility == ChoiceVisibility::Always
                    {
                        clauses.visibility = ChoiceVisibility::ShowIf {
                            condition,
                            span: kv.field_span,
                        };
                    }
                    saw_show_if = true;
                }
                "requires" => {
                    if saw_requires {
                        self.reject_choice_field(kv.key_span);
                    } else {
                        clauses.availability_requirement = self
                            .lower_choice_condition(&kv, parse_condition_expression)
                            .map(|condition| {
                                ChoiceAvailabilityRequirement::new(condition, kv.field_span)
                            });
                    }
                    saw_requires = true;
                }
                "reason" => {
                    if saw_reason {
                        self.reject_choice_field(kv.key_span);
                    } else {
                        clauses.availability_reason_override =
                            self.lower_availability_reason_override(&kv);
                    }
                    saw_reason = true;
                }
                _ => clauses.metadata_fields.push(field),
            }
        }

        clauses
    }

    fn reject_choice_field(&mut self, span: SourceSpan) {
        self.mark(SourceRecoveryClass::Metadata);
        self.diagnostics.push(malformed_header(span));
    }

    fn lower_choice_condition(
        &mut self,
        kv: &HeaderKeyValue<'_>,
        parse: fn(&str, u32, usize, &str) -> Result<ConditionExpression, ParseError>,
    ) -> Option<ConditionExpression> {
        match parse(
            self.path,
            kv.value_span.start.line(),
            source_column(kv.value_span.start.column()),
            kv.value,
        ) {
            Ok(condition) => Some(condition),
            Err(error) => {
                self.mark(SourceRecoveryClass::ConditionFunctions);
                super::super::mark_all(self.recovery);
                self.diagnostics.push(malformed_condition(error));
                None
            }
        }
    }

    fn lower_availability_reason_override(
        &mut self,
        kv: &HeaderKeyValue<'_>,
    ) -> Option<ChoiceAvailabilityReasonOverride> {
        let Some(parsed) = parse_reason_override_value(self.path, kv) else {
            self.mark(SourceRecoveryClass::Metadata);
            self.diagnostics
                .push(malformed_header(kv.value_span.clone()));
            return None;
        };
        let Ok(reason_id) = AvailabilityReasonId::new(parsed.id) else {
            self.mark(SourceRecoveryClass::Metadata);
            self.diagnostics.push(malformed_header(parsed.id_span));
            return None;
        };

        let mut reason =
            ChoiceAvailabilityReasonOverride::new(reason_id, kv.field_span.clone(), parsed.id_span);
        if let Some(argument_span) = parsed.argument_span {
            reason = reason.with_argument_span(argument_span);
        }
        Some(reason)
    }
}

#[derive(Default)]
struct ChoiceClauses<'a> {
    visibility: ChoiceVisibility,
    metadata_fields: Vec<HeaderField<'a>>,
    availability_requirement: Option<ChoiceAvailabilityRequirement>,
    availability_reason_override: Option<ChoiceAvailabilityReasonOverride>,
}
