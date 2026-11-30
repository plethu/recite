use recite_core::{
    SourceSpan,
    ast::{Argument, Effect, SourceFile},
    schema::{EffectDefinition, SchemaTypeRef},
};

use super::arguments::{ArgumentMismatch, check_argument};
use super::state::Validator;
use crate::diagnostics;

impl<'a> Validator<'a> {
    pub(super) fn validate_effect_schema(
        &mut self,
        _source_file: &'a SourceFile,
        effect: &'a Effect,
    ) {
        let Some(schema) = self.schema else {
            return;
        };

        let Some(definition) = schema.effects.get(effect.function.as_str()) else {
            self.diagnostics.push(diagnostics::unknown_effect_function(
                &effect.function,
                self.effect_function_span(effect),
            ));
            return;
        };

        if !definition.modes.contains(&effect.mode) {
            self.diagnostics.push(diagnostics::unsupported_effect_mode(
                &effect.function,
                effect.mode,
                self.effect_mode_span(effect),
            ));
        }

        self.validate_effect_arity(effect, definition);
        for (index, (argument, parameter)) in
            effect.args.iter().zip(definition.params.iter()).enumerate()
        {
            self.validate_effect_argument(effect, index, argument, &parameter.type_ref);
        }
    }

    fn validate_effect_arity(&mut self, effect: &Effect, definition: &EffectDefinition) {
        let actual = effect.args.len();
        let expected = definition.params.len();
        if actual == expected {
            return;
        }

        let span = if actual > expected {
            self.effect_arg_span(effect, expected)
        } else {
            self.effect_call_span(effect)
        };
        self.diagnostics.push(diagnostics::wrong_effect_arity(
            &effect.function,
            expected,
            actual,
            span,
        ));
    }

    fn validate_effect_argument(
        &mut self,
        effect: &Effect,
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
        let span = self.effect_arg_span(effect, index);
        self.diagnostics.push(match mismatch {
            ArgumentMismatch::WrongType(actual) => diagnostics::wrong_effect_argument_type(
                &effect.function,
                index,
                type_ref,
                actual,
                span,
            ),
            ArgumentMismatch::UnknownValue(value) => diagnostics::invalid_effect_argument_value(
                &effect.function,
                index,
                type_ref,
                value,
                span,
            ),
        });
    }

    fn effect_mode_span(&self, effect: &Effect) -> SourceSpan {
        effect
            .mode_span
            .clone()
            .unwrap_or_else(|| effect.span.clone())
    }

    fn effect_function_span(&self, effect: &Effect) -> SourceSpan {
        effect
            .function_span
            .clone()
            .unwrap_or_else(|| effect.span.clone())
    }

    fn effect_call_span(&self, effect: &Effect) -> SourceSpan {
        effect
            .call_span
            .clone()
            .unwrap_or_else(|| effect.span.clone())
    }

    fn effect_arg_span(&self, effect: &Effect, index: usize) -> SourceSpan {
        effect
            .arg_spans
            .get(index)
            .cloned()
            .unwrap_or_else(|| effect.span.clone())
    }
}
