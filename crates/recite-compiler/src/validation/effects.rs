use recite_core::{SourceSpan, ast::Effect};

use super::arguments::Call;
use super::state::Validator;
use crate::diagnostics;

impl Validator<'_> {
    pub(super) fn validate_effect_schema(&mut self, effect: &Effect) {
        let call_span = self.effect_call_span(effect);
        let call = Call {
            function: &effect.function,
            args: &effect.args,
            span: &call_span,
        };
        let Some(schema) = self.schema.loaded() else {
            self.reject_named_arguments_without_schema(&call);
            return;
        };

        let Some(definition) = schema.effects.get(effect.function.as_str()) else {
            self.diagnostics.push(diagnostics::or_lookalike(
                diagnostics::EFFECT_CALLS
                    .unknown_function(&effect.function, self.effect_function_span(effect)),
                &effect.function,
                schema.effects.keys().map(String::as_str),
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

        self.validate_call_arguments(
            schema,
            &call,
            &definition.params,
            &diagnostics::EFFECT_CALLS,
        );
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
}
