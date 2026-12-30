use recite_core::{
    ast::{Choice, ChoiceVisibility, SourceFile, Statement},
    diagnostic_contracts::compiler::conditions::{
        DUPLICATE_CHOICE_FALLBACK, MISSING_CHOICE_FALLBACK, ORPHAN_CHOICE_FALLBACK,
        UNREACHABLE_CHOICE_FALLBACK,
    },
    schema::MetadataTarget,
};

use super::super::{
    metadata::MetadataValidationContext, participation::ValidationCompleteness, state::Validator,
};
use crate::diagnostics::{self, SourceSpanOwner as O};

impl<'a> Validator<'a> {
    pub(super) fn validates_choice_groups(&self) -> bool {
        self.participation.ast_structure().is_complete()
            && self.participation.condition_functions().is_complete()
            && self.participation.metadata().is_complete()
    }

    pub(super) fn validate_choice_group(&mut self, statements: &[Statement]) {
        let mut always_visible = false;
        let mut first_guard = None;
        let mut first_fallback = None;

        for statement in statements {
            let Statement::Choice(choice) = statement else {
                continue;
            };
            match &choice.visibility {
                ChoiceVisibility::Always => always_visible = true,
                ChoiceVisibility::ShowIf { span, .. } => {
                    first_guard.get_or_insert(span);
                }
                ChoiceVisibility::Otherwise { span } => {
                    if first_fallback.is_some() {
                        self.diagnostics.push(DUPLICATE_CHOICE_FALLBACK.error(
                            "a prompt can have only one `otherwise` choice",
                            span.clone(),
                            (),
                        ));
                    } else {
                        first_fallback = Some(span);
                    }
                }
                _ => {}
            }
        }

        match (always_visible, first_guard, first_fallback) {
            (true, _, Some(span)) => self.diagnostics.push(UNREACHABLE_CHOICE_FALLBACK.error(
                "an `otherwise` choice is unreachable when another choice is always visible",
                span.clone(),
                (),
            )),
            (false, None, Some(span)) => self.diagnostics.push(ORPHAN_CHOICE_FALLBACK.error(
                "an `otherwise` choice needs an ordinary choice in the same prompt",
                span.clone(),
                (),
            )),
            (false, Some(span), None) => self.diagnostics.push(MISSING_CHOICE_FALLBACK.error(
                "a prompt with only `show_if` choices needs an `otherwise` choice",
                span.clone(),
                (),
            )),
            _ => {}
        }
    }

    pub(super) fn validate_choice(&mut self, source_file: &'a SourceFile, choice: &'a Choice) {
        self.validate_choice_visibility(choice);
        if self.participation.ast_structure() == ValidationCompleteness::Complete {
            self.validate_span(source_file, &choice.span, O::Choice);
            if let Some(span) = choice.visibility.span() {
                self.validate_span(source_file, span, O::ChoiceVisibility);
            }
            self.validate_source_text(
                source_file,
                &choice.source_text,
                O::ChoiceSourceText,
                self.participation,
            );
            self.validate_choice_interpolation(choice);
        }
        if self.participation.ast_structure() == ValidationCompleteness::Complete
            && self.participation.metadata() == ValidationCompleteness::Complete
        {
            self.validate_metadata(
                source_file,
                MetadataValidationContext {
                    target: MetadataTarget::Choice,
                    line_speaker: None,
                    block_default_speaker: None,
                    metadata: &choice.metadata,
                },
            );
        }
        if self.participation.stable_ids() == ValidationCompleteness::Complete {
            self.validate_choice_echo(choice);
        }
        if self.participation.ast_structure() == ValidationCompleteness::Complete
            && self.participation.condition_functions() == ValidationCompleteness::Complete
        {
            if let ChoiceVisibility::ShowIf { condition, .. } = &choice.visibility
                && self.validate_condition_expression(source_file, condition)
            {
                self.validate_boolean_condition_schema(condition);
            }
            if !matches!(choice.visibility, ChoiceVisibility::Otherwise { .. }) {
                self.validate_choice_availability(source_file, choice);
            }
        }

        if self.participation.stable_ids() == ValidationCompleteness::Complete {
            self.validate_choice_localisable_id(choice);
        }

        if let Some(target) = &choice.target {
            if self.participation.ast_structure() == ValidationCompleteness::Complete {
                self.validate_span(source_file, &target.span, O::ChoiceTarget);
            }
            if self.participation.block_references() == ValidationCompleteness::Complete {
                self.validate_reference(source_file, &target.target, &target.span);
            }
        } else if self.participation.ast_structure() == ValidationCompleteness::Complete {
            self.diagnostics
                .push(diagnostics::missing_choice_target(choice));
        }
    }

    fn validate_choice_availability(&mut self, source_file: &'a SourceFile, choice: &'a Choice) {
        if let Some(requirement) = &choice.availability_requirement {
            self.validate_span(
                source_file,
                &requirement.span,
                O::ChoiceAvailabilityRequirement,
            );
            if self.validate_condition_expression(source_file, &requirement.condition) {
                self.validate_boolean_condition_schema(&requirement.condition);
            }
        }
        if let Some(reason) = &choice.availability_reason_override {
            self.validate_span(source_file, &reason.span, O::ChoiceAvailabilityReason);
            self.validate_span(source_file, &reason.id_span, O::ChoiceAvailabilityReasonId);
            if let Some(span) = &reason.argument_span {
                self.validate_span(source_file, span, O::ChoiceAvailabilityReasonArguments);
            }
        }
        self.validate_choice_availability_reason(choice);
    }
}
