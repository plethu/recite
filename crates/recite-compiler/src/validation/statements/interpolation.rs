use std::collections::BTreeSet;

use recite_core::{
    PlaceholderSyntaxKind, SourceSpan,
    ast::{
        Choice, Interpolation, InterpolationBinding, InterpolationType, Line, PLURAL_COUNT_BINDING,
        PluralInput, SourceFile, SourceText,
    },
    extract_placeholder_names,
};

use super::super::state::Validator;
use crate::diagnostics::{self, InterpolationError, PluralError};

impl<'a> Validator<'a> {
    pub(super) fn validate_plural_shape(
        &mut self,
        source_file: &'a SourceFile,
        line: &'a Line,
        plural_source_text: &'a SourceText,
    ) {
        self.validate_source_text(
            source_file,
            plural_source_text,
            diagnostics::SourceSpanOwner::PluralSourceText,
            self.participation,
        );
        if line.source_text.text.contains('\n') || plural_source_text.text.contains('\n') {
            self.diagnostics.push(diagnostics::invalid_plural_line(
                line.span.clone(),
                PluralError::Newline,
            ));
        }
    }

    pub(super) fn validate_line_interpolation(&mut self, line: &Line) {
        let plural_text = line.plural_source_text.as_ref();
        match (&line.interpolation, plural_text) {
            (Interpolation::Bound(bindings), None) => {
                self.validate_bound(&line.source_text, bindings, &[]);
            }
            (Interpolation::Bound(bindings), Some(plural_text)) => {
                self.validate_bound_plural(line, plural_text, bindings);
            }
            (Interpolation::Inputs { plural }, _) => {
                self.validate_line_inputs(line, plural.as_ref());
            }
        }
    }

    pub(super) fn validate_choice_interpolation(&mut self, choice: &Choice) {
        match &choice.interpolation {
            Interpolation::Bound(bindings) => {
                self.validate_bound(&choice.source_text, bindings, &[])
            }
            Interpolation::Inputs { .. } => {
                self.validate_input_placeholders(&choice.source_text);
            }
        }
    }

    /// The text's placeholder names, or `None` after reporting its brace syntax.
    fn placeholders(&mut self, source_text: &SourceText) -> Option<BTreeSet<String>> {
        let error = match extract_placeholder_names(&source_text.text) {
            Ok(names) => return Some(names),
            Err(error) => error,
        };
        let error = match error.kind() {
            PlaceholderSyntaxKind::Unterminated => InterpolationError::Unterminated,
            PlaceholderSyntaxKind::UnescapedClosingBrace => {
                InterpolationError::UnescapedClosingBrace
            }
            PlaceholderSyntaxKind::InvalidName(name) => {
                InterpolationError::InvalidName(name.clone())
            }
        };
        self.diagnostics.push(diagnostics::invalid_interpolation(
            source_text.span.clone(),
            error,
        ));
        None
    }

    /// Reports each placeholder that names no declared input. Without a schema every placeholder
    /// reads a string input.
    fn validate_input_placeholders(&mut self, source_text: &SourceText) -> BTreeSet<String> {
        let placeholders = self.placeholders(source_text).unwrap_or_default();
        if let Some(schema) = self.schema {
            for name in &placeholders {
                if !schema.inputs.contains_key(name) {
                    self.diagnostics.push(diagnostics::invalid_interpolation(
                        source_text.span.clone(),
                        InterpolationError::UndeclaredInput(name.clone()),
                    ));
                }
            }
        }
        placeholders
    }

    fn validate_line_inputs(&mut self, line: &Line, plural: Option<&PluralInput>) {
        let singular = self.validate_input_placeholders(&line.source_text);
        let plural_text = line.plural_source_text.as_ref().map(|text| {
            let placeholders = self.validate_input_placeholders(text);
            (text, placeholders)
        });
        match (plural, plural_text) {
            (None, None) => {}
            (None, Some((text, _))) => {
                self.diagnostics.push(diagnostics::invalid_plural_line(
                    text.span.clone(),
                    PluralError::MissingInput,
                ));
            }
            (Some(input), None) => {
                self.diagnostics.push(diagnostics::invalid_plural_line(
                    input.extent.in_file(line.span.file.clone()),
                    PluralError::SingleForm,
                ));
            }
            (Some(input), Some((text, plural_placeholders))) => {
                for (source_text, placeholders) in
                    [(&line.source_text, &singular), (text, &plural_placeholders)]
                {
                    if input.name != PLURAL_COUNT_BINDING
                        && placeholders.contains(PLURAL_COUNT_BINDING)
                    {
                        self.diagnostics.push(diagnostics::invalid_plural_line(
                            source_text.span.clone(),
                            PluralError::CountPlaceholder {
                                input: input.name.clone(),
                            },
                        ));
                    }
                }
                self.validate_plural_input_type(
                    input,
                    input.extent.in_file(line.span.file.clone()),
                );
            }
        }
    }

    fn validate_plural_input_type(&mut self, input: &PluralInput, span: SourceSpan) {
        let Some(schema) = self.schema else {
            return;
        };
        let error = match schema.inputs.get(&input.name) {
            None => diagnostics::invalid_interpolation(
                span,
                InterpolationError::UndeclaredInput(input.name.clone()),
            ),
            Some(definition) if definition.value_type != InterpolationType::Integer => {
                diagnostics::invalid_plural_line(
                    span,
                    PluralError::InputType {
                        input: input.name.clone(),
                        value_type: definition.value_type,
                    },
                )
            }
            Some(_) => return,
        };
        self.diagnostics.push(error);
    }

    fn validate_bound(
        &mut self,
        source_text: &SourceText,
        bindings: &[InterpolationBinding],
        ignored_unused: &[&str],
    ) {
        let Some(placeholders) = self.placeholders(source_text) else {
            return;
        };
        let mut declared = BTreeSet::new();
        for binding in bindings {
            if !declared.insert(binding.name.as_str()) {
                self.diagnostics.push(diagnostics::invalid_interpolation(
                    source_text.span.clone(),
                    InterpolationError::Duplicate(binding.name.clone()),
                ));
            }
            if !placeholders.contains(&binding.name)
                && !ignored_unused.contains(&binding.name.as_str())
            {
                self.diagnostics.push(diagnostics::invalid_interpolation(
                    source_text.span.clone(),
                    InterpolationError::Unused(binding.name.clone()),
                ));
            }
        }
        for name in placeholders {
            if !declared.contains(name.as_str()) {
                self.diagnostics.push(diagnostics::invalid_interpolation(
                    source_text.span.clone(),
                    InterpolationError::Unbound(name),
                ));
            }
        }
    }

    fn validate_bound_plural(
        &mut self,
        line: &Line,
        plural_source_text: &SourceText,
        bindings: &[InterpolationBinding],
    ) {
        let Some(count) = bindings
            .iter()
            .find(|binding| binding.name == PLURAL_COUNT_BINDING)
        else {
            self.diagnostics.push(diagnostics::invalid_plural_line(
                plural_source_text.span.clone(),
                PluralError::MissingCount,
            ));
            self.validate_bound(&line.source_text, bindings, &[]);
            self.validate_bound(plural_source_text, bindings, &[]);
            return;
        };
        if count.value_type != InterpolationType::Integer {
            self.diagnostics.push(diagnostics::invalid_plural_line(
                line.span.clone(),
                PluralError::CountType,
            ));
        }
        let singular_placeholders =
            extract_placeholder_names(&line.source_text.text).unwrap_or_default();
        let plural_placeholders =
            extract_placeholder_names(&plural_source_text.text).unwrap_or_default();
        // A binding one form leaves out is still in use when the other form or the count reads it.
        let unused_in = |placeholders: &BTreeSet<String>, other: &BTreeSet<String>| {
            bindings
                .iter()
                .filter(|binding| {
                    !placeholders.contains(&binding.name)
                        && (binding.name == PLURAL_COUNT_BINDING || other.contains(&binding.name))
                })
                .map(|binding| binding.name.as_str())
                .collect::<Vec<_>>()
        };
        let singular_unused = unused_in(&singular_placeholders, &plural_placeholders);
        let plural_unused = unused_in(&plural_placeholders, &singular_placeholders);
        self.validate_bound(&line.source_text, bindings, &singular_unused);
        self.validate_bound(plural_source_text, bindings, &plural_unused);
    }
}
