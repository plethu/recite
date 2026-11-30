use recite_core::{
    SourceSpan,
    ast::{Argument, Choice, ConditionCall, ConditionExpression},
    schema::{ConditionDefinition, ConditionReturnType, SchemaTypeRef},
};

use super::arguments::{ArgumentMismatch, check_argument};
use super::state::Validator;
use crate::diagnostics;

impl Validator<'_> {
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

        let Some(schema) = self.schema else {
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
        let Some(schema) = self.schema else {
            return;
        };

        let Some(definition) = schema.conditions.get(call.function.as_str()) else {
            self.diagnostics
                .push(diagnostics::unknown_condition_function(
                    &call.function,
                    condition_function_span(call),
                ));
            return;
        };
        let definition = definition.clone();

        self.validate_condition_arity(call, &definition);
        for (index, (argument, parameter)) in
            call.args.iter().zip(definition.params.iter()).enumerate()
        {
            self.validate_condition_argument(call, index, argument, &parameter.type_ref);
        }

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

    fn validate_condition_arity(&mut self, call: &ConditionCall, definition: &ConditionDefinition) {
        let actual = call.args.len();
        let expected = definition.params.len();
        if actual == expected {
            return;
        }

        let span = if actual > expected {
            condition_arg_span(call, expected)
        } else {
            call.span.clone()
        };
        self.diagnostics.push(diagnostics::wrong_condition_arity(
            &call.function,
            expected,
            actual,
            span,
        ));
    }

    fn validate_condition_argument(
        &mut self,
        call: &ConditionCall,
        index: usize,
        argument: &Argument,
        type_ref: &SchemaTypeRef,
    ) {
        let Some(schema) = self.schema else {
            return;
        };
        let Err(mismatch) = check_argument(schema, argument, type_ref) else {
            return;
        };
        let span = condition_arg_span(call, index);
        self.diagnostics.push(match mismatch {
            ArgumentMismatch::WrongType(actual) => diagnostics::wrong_condition_argument_type(
                &call.function,
                index,
                type_ref,
                actual,
                span,
            ),
            ArgumentMismatch::UnknownValue(value) => diagnostics::invalid_condition_argument_value(
                &call.function,
                index,
                type_ref,
                value,
                span,
            ),
        });
    }
}

fn condition_function_span(call: &ConditionCall) -> SourceSpan {
    call.function_span
        .clone()
        .unwrap_or_else(|| call.span.clone())
}

fn condition_arg_span(call: &ConditionCall, index: usize) -> SourceSpan {
    call.arg_spans
        .get(index)
        .cloned()
        .unwrap_or_else(|| call.span.clone())
}
