use recite_core::po::PluralArm;
use recite_core::{LocaleId, MetadataEntry, ScalarValue, SpeakerId, Value};

use super::super::model::PreviewError;
use super::span::SpanWire;
use super::wire::{
    ArgumentWire, LineWire, MetadataWire, PluralAttemptWire, PluralOutcomeWire,
    PluralResolutionWire, PluralWire, ValueWire,
};
use crate::locale::{LocaleMatch, PluralResolutionAttempt, PluralResolutionOutcome};
use crate::{
    DialogueLine, DialoguePlural, DialoguePluralResolution, DialoguePluralResolutionOutcome,
};

impl LineWire {
    pub(super) fn from_line(line: &DialogueLine) -> Self {
        Self {
            id: line.id.to_string(),
            source_text: line.source_text.clone(),
            text: line.text.clone(),
            speaker: line.speaker.as_ref().map(ToString::to_string),
            metadata: line.metadata.iter().map(MetadataWire::from_entry).collect(),
            plural: line.plural.as_ref().map(PluralWire::from_plural),
        }
    }

    pub(super) fn into_line(self) -> Result<DialogueLine, PreviewError> {
        Ok(DialogueLine {
            id: recite_core::LineId::new(self.id).map_err(invalid)?,
            source_text: self.source_text,
            text: self.text,
            speaker: self
                .speaker
                .map(SpeakerId::new)
                .transpose()
                .map_err(invalid)?,
            metadata: self
                .metadata
                .into_iter()
                .map(MetadataWire::into_entry)
                .collect::<Result<Vec<_>, _>>()?,
            plural: self.plural.map(PluralWire::into_plural).transpose()?,
        })
    }
}

impl MetadataWire {
    pub(super) fn from_entry(entry: &MetadataEntry) -> Self {
        Self {
            key: entry.key.clone(),
            value: ValueWire::from_value(&entry.value),
            source_span: entry.source_span.as_ref().map(SpanWire::from),
            key_span: entry.key_span.as_ref().map(SpanWire::from),
            value_span: entry.value_span.as_ref().map(SpanWire::from),
        }
    }

    pub(super) fn into_entry(self) -> Result<MetadataEntry, PreviewError> {
        Ok(MetadataEntry {
            key: self.key,
            value: self.value.into_value()?,
            source_span: self.source_span.map(SpanWire::into_span).transpose()?,
            key_span: self.key_span.map(SpanWire::into_span).transpose()?,
            value_span: self.value_span.map(SpanWire::into_span).transpose()?,
        })
    }
}

impl ValueWire {
    fn from_value(value: &Value) -> Self {
        match value {
            Value::Scalar(value) => Self::Scalar(ArgumentWire::from_scalar(value)),
            Value::Array(values) => {
                Self::Array(values.iter().map(ArgumentWire::from_scalar).collect())
            }
        }
    }

    fn into_value(self) -> Result<Value, PreviewError> {
        match self {
            Self::Scalar(value) => Ok(Value::Scalar(value.into_scalar()?)),
            Self::Array(values) => Ok(Value::Array(
                values
                    .into_iter()
                    .map(ArgumentWire::into_scalar)
                    .collect::<Result<Vec<_>, _>>()?,
            )),
        }
    }
}

impl ArgumentWire {
    pub(super) fn from_scalar(value: &ScalarValue) -> Self {
        match value {
            ScalarValue::String(value) => Self::String(value.clone()),
            ScalarValue::Integer(value) => Self::Integer(*value),
            ScalarValue::Float(value) => Self::Float(*value),
            ScalarValue::Boolean(value) => Self::Boolean(*value),
        }
    }

    pub(super) fn into_scalar(self) -> Result<ScalarValue, PreviewError> {
        Ok(match self {
            Self::String(value) => ScalarValue::String(value),
            Self::Integer(value) => ScalarValue::Integer(value),
            Self::Float(value) => ScalarValue::Float(value),
            Self::Boolean(value) => ScalarValue::Boolean(value),
            Self::Identifier(_) => return Err(invalid("identifier is not a metadata scalar")),
        })
    }
}

impl PluralWire {
    fn from_plural(plural: &DialoguePlural) -> Self {
        let selected_arm = PluralArm::new(plural.selected_arm);
        Self {
            singular_source_text: plural.singular_source_text.clone(),
            plural_source_text: plural.plural_source_text.clone(),
            count: plural.count,
            selected_arm,
            resolution: PluralResolutionWire::from_resolution(&plural.resolution, selected_arm),
        }
    }

    fn into_plural(self) -> Result<DialoguePlural, PreviewError> {
        Ok(DialoguePlural {
            singular_source_text: self.singular_source_text,
            plural_source_text: self.plural_source_text,
            count: self.count,
            selected_arm: self.selected_arm.index(),
            resolution: self.resolution.into_resolution(self.selected_arm)?,
        })
    }
}

impl PluralResolutionWire {
    /// Encodes the outcome into the saved record, which repeats the selected
    /// arm as either the matched or the source-fallback arm.
    fn from_resolution(resolution: &DialoguePluralResolution, selected_arm: PluralArm) -> Self {
        let attempts = resolution
            .attempts
            .iter()
            .map(PluralAttemptWire::from_attempt)
            .collect();
        let outcome = &resolution.outcome;
        let matched = resolution.matched();
        Self {
            attempts,
            matched_locale: matched.map(|matched| matched.locale.to_string()),
            matched_context: matched.map(|matched| matched.context.clone()),
            matched_key: matched.map(|matched| matched.key.clone()),
            matched_arm: outcome
                .matched_arm(selected_arm.index())
                .map(PluralArm::new),
            source_fallback_arm: outcome
                .source_fallback_arm(selected_arm.index())
                .map(PluralArm::new),
            outcome: match outcome {
                DialoguePluralResolutionOutcome::Translated { .. } => PluralOutcomeWire::Translated,
                DialoguePluralResolutionOutcome::EnglishSourceFallback => {
                    PluralOutcomeWire::EnglishSourceFallback
                }
            },
        }
    }

    /// Decodes the saved record, rejecting arms that disagree with the
    /// selected arm and match fields that disagree with the outcome.
    pub(super) fn into_resolution(
        self,
        selected_arm: PluralArm,
    ) -> Result<DialoguePluralResolution, PreviewError> {
        let attempts = self
            .attempts
            .into_iter()
            .map(PluralAttemptWire::into_attempt)
            .collect::<Result<Vec<_>, _>>()?;
        let matched = match (self.matched_locale, self.matched_context, self.matched_key) {
            (Some(locale), Some(context), Some(key)) => Some(LocaleMatch {
                locale: LocaleId::new(locale).map_err(invalid)?,
                context,
                key,
            }),
            (None, None, None) => None,
            _ => return Err(invalid("partial plural match")),
        };
        let outcome = match (self.outcome, self.matched_arm, self.source_fallback_arm) {
            (PluralOutcomeWire::Translated, Some(arm), None) if arm == selected_arm => {
                DialoguePluralResolutionOutcome::Translated { matched }
            }
            (PluralOutcomeWire::EnglishSourceFallback, None, Some(arm))
                if arm == selected_arm && matched.is_none() =>
            {
                DialoguePluralResolutionOutcome::EnglishSourceFallback
            }
            _ => return Err(invalid("inconsistent plural resolution")),
        };
        Ok(DialoguePluralResolution { attempts, outcome })
    }
}

impl PluralAttemptWire {
    fn from_attempt(attempt: &PluralResolutionAttempt) -> Self {
        Self {
            locale: attempt.locale.to_string(),
            context: attempt.context.clone(),
            key: attempt.key.clone(),
            selected_arm: attempt.selected_arm.map(PluralArm::new),
            outcome: match attempt.outcome {
                PluralResolutionOutcome::MissingPluralForms => {
                    PluralOutcomeWire::MissingPluralForms
                }
                PluralResolutionOutcome::MissingEntry => PluralOutcomeWire::MissingEntry,
                PluralResolutionOutcome::MissingTranslation => {
                    PluralOutcomeWire::MissingTranslation
                }
                PluralResolutionOutcome::Matched => PluralOutcomeWire::Matched,
            },
        }
    }

    fn into_attempt(self) -> Result<PluralResolutionAttempt, PreviewError> {
        Ok(PluralResolutionAttempt {
            locale: LocaleId::new(self.locale).map_err(invalid)?,
            context: self.context,
            key: self.key,
            selected_arm: self.selected_arm.map(PluralArm::index),
            outcome: match self.outcome {
                PluralOutcomeWire::MissingPluralForms => {
                    PluralResolutionOutcome::MissingPluralForms
                }
                PluralOutcomeWire::MissingEntry => PluralResolutionOutcome::MissingEntry,
                PluralOutcomeWire::MissingTranslation => {
                    PluralResolutionOutcome::MissingTranslation
                }
                PluralOutcomeWire::Matched => PluralResolutionOutcome::Matched,
                _ => return Err(invalid("invalid plural attempt outcome")),
            },
        })
    }
}

fn invalid(error: impl std::fmt::Display) -> PreviewError {
    PreviewError::SnapshotDecodeFailed {
        reason: error.to_string(),
    }
}
