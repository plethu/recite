use std::borrow::Cow;

use recite_core::{
    BlockId, SourceExtent, SourceRecoveryClass, SourceSpan, SpeakerId,
    ast::{
        BlockReference, ChoiceEcho, ChoiceInterpolation, DivertTarget, InterpolationBinding,
        InterpolationType, LineInterpolation, PluralInput, SourceMetadata, SourceMetadataEntry,
    },
};

use crate::diagnostics::{
    header_prose, malformed_divert_target, malformed_header, plural_on_choice, plural_with_bind,
};
use crate::header::{HeaderField, HeaderKeyValue};
use crate::source::span_for_text;

use super::Lowerer;
use super::metadata_values::{choice_echo, metadata_entry};
use recite_core::lexical::{BIND_FIELD, PLURAL_FIELD, SPEAKER_FIELD, is_placeholder_name};

/// A header's `bind=` and `plural=` fields, which together decide where its placeholders get their
/// values.
#[derive(Default)]
struct InterpolationFields {
    /// Present once any `bind=` field appears, malformed or not, so a line with a broken binding
    /// doesn't fall back to reading inputs.
    bound: Option<BoundFields>,
    plural: Option<(PluralInput, SourceSpan)>,
}

#[derive(Default)]
struct BoundFields {
    bindings: Vec<InterpolationBinding>,
    fields: Vec<SourceExtent>,
}

impl Lowerer<'_, '_> {
    /// An author who writes dialogue on the header line produces a run of bare words. Report the
    /// run once, as text that belongs on the indented line below, and lower only the real
    /// `key=value` fields. A single bare word stays a malformed field, as a mistyped key usually is.
    fn without_header_prose<'h, 'f>(
        &mut self,
        fields: &'h [HeaderField<'f>],
    ) -> Cow<'h, [HeaderField<'f>]> {
        // Headers almost never carry prose, so look before allocating anything. A single bare
        // word has no last field distinct from its first and stays a malformed field.
        let mut bare = fields.iter().filter(|field| !field.text.contains('='));
        let (Some(first), Some(last)) = (bare.next(), bare.next_back()) else {
            return Cow::Borrowed(fields);
        };
        let span = SourceSpan {
            end: span_for_text(self.path, last.line, last.column, last.text).end,
            ..span_for_text(self.path, first.line, first.column, first.text)
        };
        self.mark(SourceRecoveryClass::Metadata);
        self.diagnostics.push(header_prose(span));
        Cow::Owned(
            fields
                .iter()
                .filter(|field| field.text.contains('='))
                .copied()
                .collect(),
        )
    }

    pub(super) fn lower_speaker_metadata(
        &mut self,
        fields: &[HeaderField<'_>],
    ) -> (
        Option<(SpeakerId, SourceExtent)>,
        SourceMetadata,
        LineInterpolation,
    ) {
        let fields = &self.without_header_prose(fields);
        let mut speaker = None;
        let mut metadata = SourceMetadata::new();
        let mut interpolation = InterpolationFields::default();

        for field in fields.iter().copied() {
            let Some(kv) = self.valid_key_value(field) else {
                continue;
            };

            if kv.key == SPEAKER_FIELD {
                speaker = self
                    .speaker_from_value(&kv)
                    .map(|value| (value, SourceExtent::of(&kv.value_span)));
                continue;
            }

            if kv.key == BIND_FIELD {
                self.lower_bind_field(&kv, &mut interpolation);
                continue;
            }

            if kv.key == PLURAL_FIELD {
                self.lower_plural_field(&kv, &mut interpolation);
                continue;
            }

            if let Some(entry) = self.metadata_entry(kv) {
                metadata.push(entry);
            }
        }

        (
            speaker,
            metadata,
            self.finish_line_interpolation(interpolation),
        )
    }

    pub(super) fn lower_choice_metadata(
        &mut self,
        fields: &[HeaderField<'_>],
    ) -> (SourceMetadata, ChoiceEcho, ChoiceInterpolation) {
        let fields = &self.without_header_prose(fields);
        let mut metadata = SourceMetadata::new();
        let mut echo = ChoiceEcho::None;
        let mut interpolation = InterpolationFields::default();

        for field in fields.iter().copied() {
            let Some(kv) = self.valid_key_value(field) else {
                continue;
            };

            if kv.key == "echo" {
                if let Some(parsed) = choice_echo(kv.value) {
                    echo = parsed;
                } else {
                    self.mark(SourceRecoveryClass::Metadata);
                    self.diagnostics.push(malformed_header(kv.value_span));
                }
                continue;
            }

            if kv.key == BIND_FIELD {
                self.lower_bind_field(&kv, &mut interpolation);
                continue;
            }

            if kv.key == PLURAL_FIELD {
                self.mark(SourceRecoveryClass::Metadata);
                self.diagnostics.push(plural_on_choice(kv.field_span));
                continue;
            }

            if let Some(entry) = self.metadata_entry(kv) {
                metadata.push(entry);
            }
        }

        let interpolation = match interpolation.bound {
            Some(BoundFields { bindings, fields }) => {
                ChoiceInterpolation::Bound { bindings, fields }
            }
            None => ChoiceInterpolation::Inputs,
        };
        (metadata, echo, interpolation)
    }

    fn lower_bind_field(&mut self, kv: &HeaderKeyValue<'_>, fields: &mut InterpolationFields) {
        let binding = self.interpolation_binding(kv);
        let bound = fields.bound.get_or_insert_default();
        bound.bindings.extend(binding);
        bound.fields.push(SourceExtent::of(&kv.field_span));
    }

    fn lower_plural_field(&mut self, kv: &HeaderKeyValue<'_>, fields: &mut InterpolationFields) {
        if fields.plural.is_some() || !is_placeholder_name(kv.value) {
            self.mark(SourceRecoveryClass::Metadata);
            self.diagnostics
                .push(malformed_header(kv.field_span.clone()));
            return;
        }
        let input = PluralInput::new(kv.value, SourceExtent::of(&kv.value_span));
        fields.plural = Some((input, kv.field_span.clone()));
    }

    fn finish_line_interpolation(&mut self, fields: InterpolationFields) -> LineInterpolation {
        match (fields.bound, fields.plural) {
            (None, plural) => LineInterpolation::Inputs {
                plural: plural.map(|(input, _)| input),
            },
            (Some(BoundFields { bindings, fields }), plural) => {
                if let Some((_, span)) = plural {
                    self.mark(SourceRecoveryClass::Metadata);
                    self.diagnostics.push(plural_with_bind(span));
                }
                LineInterpolation::Bound { bindings, fields }
            }
        }
    }

    fn interpolation_binding(&mut self, kv: &HeaderKeyValue<'_>) -> Option<InterpolationBinding> {
        let Some(value) = kv
            .value
            .strip_prefix("(")
            .and_then(|value| value.strip_suffix(')'))
        else {
            self.mark(SourceRecoveryClass::Metadata);
            self.diagnostics
                .push(malformed_header(kv.value_span.clone()));
            return None;
        };
        let Some((name, value)) = value.split_once(':') else {
            self.mark(SourceRecoveryClass::Metadata);
            self.diagnostics
                .push(malformed_header(kv.value_span.clone()));
            return None;
        };
        let Some((value_type, value)) = value.split_once("=$") else {
            self.mark(SourceRecoveryClass::Metadata);
            self.diagnostics
                .push(malformed_header(kv.value_span.clone()));
            return None;
        };
        let Some(value_type) = InterpolationType::from_spelling(value_type) else {
            self.mark(SourceRecoveryClass::Metadata);
            let type_column = kv.value_span.start.column() as usize + 1 + name.chars().count() + 1;
            self.diagnostics
                .push(malformed_header(crate::source::span_for_text(
                    self.path,
                    kv.value_span.start.line(),
                    type_column,
                    value_type,
                )));
            return None;
        };
        if !is_placeholder_name(name) || !is_placeholder_name(value) {
            self.mark(SourceRecoveryClass::Metadata);
            self.diagnostics
                .push(malformed_header(kv.value_span.clone()));
            return None;
        }
        Some(InterpolationBinding::new(name, value, value_type))
    }

    pub(super) fn valid_key_value<'a>(
        &mut self,
        field: HeaderField<'a>,
    ) -> Option<HeaderKeyValue<'a>> {
        let Some(kv) = field.key_value(self.path) else {
            self.mark(SourceRecoveryClass::Metadata);
            self.diagnostics
                .push(malformed_header(field.span(self.path)));
            return None;
        };

        if kv.key.is_empty() || kv.value.is_empty() {
            self.mark(SourceRecoveryClass::Metadata);
            self.diagnostics.push(malformed_header(kv.field_span));
            return None;
        }

        Some(kv)
    }

    pub(super) fn speaker_from_value(&mut self, kv: &HeaderKeyValue<'_>) -> Option<SpeakerId> {
        match SpeakerId::new(kv.value) {
            Ok(speaker) => Some(speaker),
            Err(_) => {
                self.mark(SourceRecoveryClass::Metadata);
                self.diagnostics
                    .push(malformed_header(kv.value_span.clone()));
                None
            }
        }
    }

    pub(super) fn metadata_entry(&mut self, kv: HeaderKeyValue<'_>) -> Option<SourceMetadataEntry> {
        match metadata_entry(kv) {
            Ok(entry) => Some(entry),
            Err(span) => {
                self.mark(SourceRecoveryClass::Metadata);
                self.diagnostics.push(malformed_header(span));
                None
            }
        }
    }

    pub(super) fn divert_target(&mut self, field: HeaderField<'_>) -> Option<DivertTarget> {
        if field.text == recite_core::ast::END_DIVERT_TARGET {
            return Some(DivertTarget::End);
        }

        let reference = if let Some((file, block_id)) = field.text.split_once("::") {
            if file.is_empty() || block_id.is_empty() || block_id.contains("::") {
                self.mark(SourceRecoveryClass::BlockReferences);
                self.diagnostics
                    .push(malformed_divert_target(field.span(self.path)));
                return None;
            }

            let Ok(block_id) = BlockId::new(block_id) else {
                self.mark(SourceRecoveryClass::BlockReferences);
                self.diagnostics
                    .push(malformed_divert_target(field.span(self.path)));
                return None;
            };

            let block_id_span = span_for_text(
                self.path,
                field.line,
                field.column + file.chars().count() + 2,
                block_id.as_str(),
            );
            BlockReference::external(file, block_id).with_spans(
                Some(span_for_text(self.path, field.line, field.column, file)),
                block_id_span,
            )
        } else {
            let Ok(block_id) = BlockId::new(field.text) else {
                self.mark(SourceRecoveryClass::BlockReferences);
                self.diagnostics
                    .push(malformed_divert_target(field.span(self.path)));
                return None;
            };

            BlockReference::local(block_id).with_spans(
                None,
                span_for_text(self.path, field.line, field.column, field.text),
            )
        };

        Some(DivertTarget::Block(reference))
    }
}
