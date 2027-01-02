use crate::{
    ScalarValue, Value,
    compiled::{
        CompiledArgument, CompiledAvailabilityReasonArgValue, CompiledChoiceEcho,
        CompiledConditionCall, CompiledConditionExpression, CompiledDialogue,
        CompiledInterpolationBinding, CompiledInterpolationMode, CompiledMatchPattern,
    },
};

use super::super::condition::Root;
use super::super::{EnvelopeError, index, wire_size};

// Count stored references. Resolved paths and mapped reason IDs use table
// indices, and Legacy authored text uses the decoded reference.
pub(super) fn body_byte_len(
    dialogue: &CompiledDialogue,
    roots: &[Root<'_>],
) -> Result<usize, EnvelopeError> {
    let mut size = Size::default();
    for entry in dialogue.block_lookup.as_slice() {
        size.add(entry.id.as_str())?;
    }
    for entry in dialogue.line_lookup.as_slice() {
        size.add(entry.id.as_str())?;
    }
    for entry in dialogue.choice_lookup.as_slice() {
        size.add(entry.id.as_str())?;
    }
    for source in &dialogue.sources {
        size.add(&source.path)?;
        size.add(source.fingerprint.algorithm().as_str())?;
    }
    for block in &dialogue.blocks {
        size.add(block.id.as_str())?;
    }
    for speaker in &dialogue.speakers {
        size.add(speaker.id.as_str())?;
    }
    for metadata in &dialogue.metadata {
        size.add(&metadata.key)?;
        match &metadata.value {
            Value::Scalar(value) => size.scalar(value)?,
            Value::Array(values) => {
                for value in values {
                    size.scalar(value)?;
                }
            }
        }
    }
    for effect in &dialogue.effects {
        size.add(effect.id.as_str())?;
        size.call(&effect.function, &effect.args)?;
    }
    for root in roots {
        match root {
            Root::Expression(expression) => size.expression(expression)?,
            Root::DirectCall(call) => size.call(&call.function, &call.args)?,
        }
    }
    size.reasons(dialogue)?;
    size.text(dialogue)?;
    for arm in &dialogue.match_arms {
        if let CompiledMatchPattern::Variant(variant) = &arm.pattern {
            size.add(variant)?;
        }
    }
    index(size.0)
}

#[derive(Default)]
struct Size(u32);

impl Size {
    fn reasons(&mut self, dialogue: &CompiledDialogue) -> Result<(), EnvelopeError> {
        for reason in &dialogue.availability_reasons {
            self.add(reason.id.as_str())?;
            self.add(&reason.template)?;
            self.add(reason.id.as_str())?;
        }
        for mapping in &dialogue.condition_availability_reasons {
            self.add(&mapping.function)?;
            self.add(&mapping.function)?;
            for argument in &mapping.args {
                self.add(&argument.name)?;
                if let CompiledAvailabilityReasonArgValue::Literal(value) = &argument.value {
                    self.scalar(value)?;
                }
            }
        }
        Ok(())
    }

    fn text(&mut self, dialogue: &CompiledDialogue) -> Result<(), EnvelopeError> {
        for line in &dialogue.lines {
            self.add(line.id.as_str())?;
            self.interpolation(
                line.interpolation_mode,
                &line.source_text,
                &line.authored_source_text,
                &line.interpolation_bindings,
            )?;
            for text in [
                line.plural_source_text.as_deref(),
                line.authored_plural_source_text.as_deref(),
            ]
            .into_iter()
            .flatten()
            {
                self.add(text)?;
            }
        }
        for choice in &dialogue.choices {
            self.add(choice.id.as_str())?;
            self.interpolation(
                choice.interpolation_mode,
                &choice.source_text,
                &choice.authored_source_text,
                &choice.interpolation_bindings,
            )?;
            if let Some(text) = &choice.availability_requirement_source_text {
                self.add(text)?;
            }
            if let Some(reason) = &choice.availability_reason_override {
                self.add(reason.as_str())?;
            }
            if let CompiledChoiceEcho::ExplicitLine(id) = &choice.echo {
                self.add(id.as_str())?;
            }
        }
        Ok(())
    }

    #[inline]
    fn add(&mut self, value: &str) -> Result<(), EnvelopeError> {
        self.0 = self
            .0
            .checked_add(wire_size(value.len())?)
            .ok_or(EnvelopeError::Size)?;
        Ok(())
    }

    fn scalar(&mut self, value: &ScalarValue) -> Result<(), EnvelopeError> {
        if let ScalarValue::String(value) = value {
            self.add(value)?;
        }
        Ok(())
    }

    fn call(&mut self, function: &str, args: &[CompiledArgument]) -> Result<(), EnvelopeError> {
        self.add(function)?;
        for arg in args {
            match arg {
                CompiledArgument::Identifier(name) => self.add(name)?,
                CompiledArgument::Value(value) => self.scalar(value)?,
            }
        }
        Ok(())
    }

    fn expression(
        &mut self,
        expression: &CompiledConditionExpression,
    ) -> Result<(), EnvelopeError> {
        match expression {
            CompiledConditionExpression::Call(CompiledConditionCall { function, args }) => {
                self.call(function, args)?;
            }
            CompiledConditionExpression::And(children)
            | CompiledConditionExpression::Or(children) => {
                for child in children {
                    self.expression(child)?;
                }
            }
            CompiledConditionExpression::Not(child) => self.expression(child)?,
        }
        Ok(())
    }

    fn interpolation(
        &mut self,
        mode: CompiledInterpolationMode,
        decoded: &str,
        authored: &str,
        bindings: &[CompiledInterpolationBinding],
    ) -> Result<(), EnvelopeError> {
        self.add(decoded)?;
        if mode == CompiledInterpolationMode::Current {
            self.add(authored)?;
        }
        for binding in bindings {
            self.add(&binding.name)?;
            self.add(&binding.value)?;
        }
        Ok(())
    }
}
