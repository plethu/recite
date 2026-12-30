use recite_core::{
    SourceSpan,
    ast::{Choice, ChoiceVisibility, ConditionCall, ConditionExpression},
    diagnostic_contracts::compiler::conditions::{
        FALLBACK_CHOICE_AVAILABILITY, UNSUPPORTED_CHOICE_VISIBILITY,
    },
    schema::ConditionReturnType,
};

use super::arguments::Call;
use super::state::Validator;
use crate::diagnostics;

impl Validator<'_> {
    pub(super) fn validate_choice_visibility(&mut self, choice: &Choice) {
        if let Some(span) = choice.visibility.span() {
            self.diagnostics.push(UNSUPPORTED_CHOICE_VISIBILITY.error(
                "this compiler does not yet support choice visibility",
                span.clone(),
                (),
            ));
        }

        if matches!(choice.visibility, ChoiceVisibility::Otherwise { .. }) {
            let requirement = choice
                .availability_requirement
                .as_ref()
                .map(|clause| &clause.span);
            let reason = choice
                .availability_reason_override
                .as_ref()
                .map(|clause| &clause.span);
            for span in requirement.into_iter().chain(reason) {
                self.diagnostics.push(FALLBACK_CHOICE_AVAILABILITY.error(
                    "an `otherwise` choice cannot declare `requires` or `reason`",
                    span.clone(),
                    (),
                ));
            }
        }
    }

    pub(super) fn validate_boolean_condition_schema(&mut self, condition: &ConditionExpression) {
        match condition {
            ConditionExpression::Call(call) => self.validate_condition_call_schema(call, true),
            ConditionExpression::And(group) | ConditionExpression::Or(group) => {
                for expression in &group.expressions {
                    self.validate_boolean_condition_schema(expression);
                }
            }
            ConditionExpression::Not(unary) | ConditionExpression::Grouped(unary) => {
                self.validate_boolean_condition_schema(&unary.expression);
            }
        }
    }

    pub(super) fn validate_match_scrutinee_schema(&mut self, call: &ConditionCall) {
        self.validate_condition_call_schema(call, false);
    }

    pub(super) fn validate_choice_availability_reason(&mut self, choice: &Choice) {
        let Some(reason) = &choice.availability_reason_override else {
            return;
        };

        if choice.availability_requirement.is_none() {
            self.diagnostics
                .push(diagnostics::availability_reason_without_requirement(
                    reason.reason_id.as_str(),
                    reason.span.clone(),
                ));
        }

        if let Some(argument_span) = &reason.argument_span {
            self.diagnostics
                .push(diagnostics::parameterized_availability_reason_override(
                    reason.reason_id.as_str(),
                    argument_span.clone(),
                ));
        }

        let Some(schema) = self.schema.loaded() else {
            return;
        };
        let Some(definition) = schema.availability_reasons.get(&reason.reason_id) else {
            self.diagnostics
                .push(diagnostics::unknown_availability_reason_override(
                    reason.reason_id.as_str(),
                    reason.id_span.clone(),
                ));
            return;
        };

        if !definition.params.is_empty() {
            self.diagnostics
                .push(diagnostics::parameterized_availability_reason_override(
                    reason.reason_id.as_str(),
                    reason.id_span.clone(),
                ));
        }
    }

    fn validate_condition_call_schema(&mut self, call: &ConditionCall, requires_bool: bool) {
        let arguments = Call {
            function: &call.function,
            args: &call.args,
            span: &call.span,
        };
        let Some(schema) = self.schema.loaded() else {
            self.reject_named_arguments_without_schema(&arguments);
            return;
        };

        let Some(definition) = schema.conditions.get(call.function.as_str()) else {
            self.diagnostics.push(diagnostics::or_lookalike(
                diagnostics::CONDITION_CALLS
                    .unknown_function(&call.function, condition_function_span(call)),
                &call.function,
                schema.conditions.keys().map(String::as_str),
            ));
            return;
        };

        self.validate_call_arguments(
            schema,
            &arguments,
            &definition.params,
            &diagnostics::CONDITION_CALLS,
        );

        match (&definition.returns, requires_bool) {
            (ConditionReturnType::Bool, true) | (ConditionReturnType::Enum(_), false) => {}
            (actual, true) => self
                .diagnostics
                .push(diagnostics::wrong_condition_return_type(
                    &call.function,
                    diagnostics::ConditionReturnRequirement::Bool,
                    actual,
                    condition_function_span(call),
                )),
            (actual, false) => self
                .diagnostics
                .push(diagnostics::wrong_condition_return_type(
                    &call.function,
                    diagnostics::ConditionReturnRequirement::Enum,
                    actual,
                    condition_function_span(call),
                )),
        }
    }
}

fn condition_function_span(call: &ConditionCall) -> SourceSpan {
    call.function_span
        .clone()
        .unwrap_or_else(|| call.span.clone())
}
