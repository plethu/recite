use std::collections::BTreeSet;

use recite_core::{
    PlaceholderSyntaxKind, SourceSpan,
    ast::{
        Choice, ChoiceInterpolation, InterpolationBinding, InterpolationType, Line,
        LineInterpolation, PLURAL_COUNT_BINDING, PluralInput, SourceFile, SourceText,
    },
    extract_placeholder_names, placeholder_name_range,
};

use super::super::participation::ValidationCompleteness;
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
            (LineInterpolation::Bound { bindings, .. }, None) => {
                self.validate_bound(&line.source_text, bindings, &[]);
            }
            (LineInterpolation::Bound { bindings, .. }, Some(plural_text)) => {
                self.validate_bound_plural(line, plural_text, bindings);
            }
            (LineInterpolation::Inputs { plural }, _) => {
                self.validate_line_inputs(line, plural.as_ref());
            }
        }
    }

    pub(super) fn validate_choice_interpolation(&mut self, choice: &Choice) {
        match &choice.interpolation {
            ChoiceInterpolation::Bound { bindings, .. } => {
                self.validate_bound(&choice.source_text, bindings, &[]);
            }
            ChoiceInterpolation::Inputs => {
                let placeholders = self.placeholders(&choice.source_text).unwrap_or_default();
                self.validate_declared(&choice.source_text, &placeholders, &[]);
            }
        }
    }

    /// A header field the parser rejected, such as a malformed `plural=` or `bind=`, leaves the
    /// header incomplete. Reporting a field as missing would then contradict the parse error.
    fn header_fields_complete(&self) -> bool {
        self.participation.metadata() == ValidationCompleteness::Complete
    }

    /// The text's placeholder names, or `None` after reporting its brace syntax.
    fn placeholders(&mut self, source_text: &SourceText) -> Option<BTreeSet<String>> {
        let error = match extract_placeholder_names(&source_text.text) {
            Ok(names) => return Some(names),
            Err(error) => error,
        };
        let span = source_text.span_of(error.range());
        let error = match error.kind() {
            PlaceholderSyntaxKind::Unterminated => InterpolationError::Unterminated,
            PlaceholderSyntaxKind::UnescapedClosingBrace => {
                InterpolationError::UnescapedClosingBrace
            }
            PlaceholderSyntaxKind::InvalidName(name) => {
                InterpolationError::InvalidName(name.clone())
            }
        };
        self.diagnostics
            .push(diagnostics::invalid_interpolation(span, error));
        None
    }

    /// Reports each placeholder that names no declared input, except those `reported` elsewhere.
    /// Without a schema every placeholder reads a string input.
    fn validate_declared(
        &mut self,
        source_text: &SourceText,
        placeholders: &BTreeSet<String>,
        reported: &[&str],
    ) {
        let Some(schema) = self.schema.loaded() else {
            return;
        };
        for name in placeholders {
            if !schema.inputs.contains_key(name) && !reported.contains(&name.as_str()) {
                let span = placeholder_name_range(&source_text.text, name).map_or_else(
                    || source_text.span.clone(),
                    |range| source_text.span_of(range),
                );
                self.diagnostics.push(diagnostics::or_lookalike(
                    diagnostics::invalid_interpolation(
                        span,
                        InterpolationError::UndeclaredInput(name.clone()),
                    ),
                    name,
                    schema.inputs.keys().map(String::as_str),
                ));
            }
        }
    }

    fn validate_line_inputs(&mut self, line: &Line, plural: Option<&PluralInput>) {
        let singular = self.placeholders(&line.source_text).unwrap_or_default();
        let Some(plural_text) = line.plural_source_text.as_ref() else {
            self.validate_declared(&line.source_text, &singular, &[]);
            if let Some(input) = plural {
                self.diagnostics.push(diagnostics::invalid_plural_line(
                    input.extent.in_file(line.span.file.clone()),
                    PluralError::SingleForm,
                ));
            }
            return;
        };
        let plural_placeholders = self.placeholders(plural_text).unwrap_or_default();
        let Some(input) = plural else {
            self.validate_declared(&line.source_text, &singular, &[]);
            self.validate_declared(plural_text, &plural_placeholders, &[]);
            if self.header_fields_complete() {
                self.diagnostics.push(diagnostics::invalid_plural_line(
                    plural_text.span.clone(),
                    PluralError::MissingInput,
                ));
            }
            return;
        };
        self.validate_plural_input_type(input, input.extent.in_file(line.span.file.clone()));
        for (source_text, placeholders) in [
            (&line.source_text, &singular),
            (plural_text, &plural_placeholders),
        ] {
            // The plural input is reported once, on `plural=`; a `{count}` that reads another
            // input is reported as that mistake rather than as an undeclared input.
            let misread_count =
                input.name != PLURAL_COUNT_BINDING && placeholders.contains(PLURAL_COUNT_BINDING);
            let mut reported = vec![input.name.as_str()];
            if misread_count {
                reported.push(PLURAL_COUNT_BINDING);
                self.diagnostics.push(diagnostics::invalid_plural_line(
                    source_text.span.clone(),
                    PluralError::CountPlaceholder {
                        input: input.name.clone(),
                    },
                ));
            }
            self.validate_declared(source_text, placeholders, &reported);
        }
    }

    fn validate_plural_input_type(&mut self, input: &PluralInput, span: SourceSpan) {
        let Some(schema) = self.schema.loaded() else {
            return;
        };
        let error = match schema.inputs.get(&input.name) {
            None => diagnostics::or_lookalike(
                diagnostics::invalid_interpolation(
                    span,
                    InterpolationError::UndeclaredInput(input.name.clone()),
                ),
                &input.name,
                schema.inputs.keys().map(String::as_str),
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
            if self.header_fields_complete() {
                self.diagnostics.push(diagnostics::invalid_plural_line(
                    plural_source_text.span.clone(),
                    PluralError::MissingCount,
                ));
            }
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
