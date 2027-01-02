use recite_core::compiled::views::DialogueReadError;
use recite_core::{
    ChoiceId, EffectId, LineId, LocaleId, SpeakerId, Value,
    compiled::{
        LineIndex, MetadataIndex, MetadataRange, SpeakerIndex,
        views::{Arguments, ChoiceView, EchoView, EffectView, MetadataValueView},
    },
};

use crate::DialogueError;
use crate::event::{
    ChoiceAvailability, ChoiceEchoMode, DialogueChoice, DialogueEffectRequest, DialogueLine,
};
use crate::locale::{InterpolationValueProvider, LocaleProvider, TextDomain};
use crate::{ConditionArgument, DialogueArgument};

use super::asset::AssetView;
use super::trace::DialogueTrace;

/// Options used to resolve localised runtime output.
///
/// By default, runtime output uses the source text stored in the compiled
/// dialogue. Attach a [`LocaleProvider`] to look up text for the session locale;
/// attach a variant when the provider should resolve an explicit grammatical or
/// register variant such as formal/informal, masculine/feminine, or
/// polite/casual.
///
/// If no session locale is configured, or no provider is attached, source text
/// is emitted unchanged.
#[derive(Clone, Copy, Default)]
pub struct LocaleResolution<'a> {
    provider: Option<&'a dyn LocaleProvider>,
    variant: Option<&'a str>,
    values: Option<&'a dyn InterpolationValueProvider>,
    trace: Option<&'a DialogueTrace>,
    require_plural_arm_count: bool,
}

impl<'a> LocaleResolution<'a> {
    /// Creates locale resolution options that emit source text.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Resolves text through the provided locale provider.
    #[must_use]
    pub fn with_provider(mut self, provider: &'a dyn LocaleProvider) -> Self {
        self.provider = Some(provider);
        self
    }

    /// Requests an explicit grammatical or register variant.
    #[must_use]
    pub fn with_variant(mut self, variant: &'a str) -> Self {
        self.variant = Some(variant);
        self
    }

    /// Supplies typed caller-owned values for named interpolation bindings.
    #[must_use]
    pub fn with_values(mut self, values: &'a dyn InterpolationValueProvider) -> Self {
        self.values = Some(values);
        self
    }

    /// Captures selected localized templates for trace/debug consumers.
    #[must_use]
    pub fn with_trace(mut self, trace: &'a DialogueTrace) -> Self {
        self.trace = Some(trace);
        self
    }

    pub(crate) fn with_preview_plural_arm_validation(mut self) -> Self {
        self.require_plural_arm_count = true;
        self
    }

    /// Returns the locale provider used for resolution, if any.
    #[must_use]
    pub fn provider(&self) -> Option<&'a dyn LocaleProvider> {
        self.provider
    }

    /// Returns the provider-specific variant used for resolution, if any.
    #[must_use]
    pub fn variant(&self) -> Option<&'a str> {
        self.variant
    }

    #[must_use]
    pub fn values(&self) -> Option<&'a dyn InterpolationValueProvider> {
        self.values
    }
}

#[derive(Clone, Copy)]
pub(super) struct LocaleLookup<'a> {
    pub(super) locale: Option<&'a LocaleId>,
    pub(super) variant: Option<&'a str>,
    pub(super) provider: Option<&'a dyn LocaleProvider>,
    pub(super) values: Option<&'a dyn InterpolationValueProvider>,
    pub(super) trace: Option<&'a super::trace::DialogueTrace>,
    pub(super) require_plural_arm_count: bool,
}

impl<'a> LocaleLookup<'a> {
    pub(super) fn source() -> Self {
        Self {
            locale: None,
            variant: None,
            provider: None,
            values: None,
            trace: None,
            require_plural_arm_count: false,
        }
    }

    pub(super) fn from_resolution(
        locale: Option<&'a LocaleId>,
        resolution: LocaleResolution<'a>,
    ) -> Self {
        Self {
            locale,
            variant: resolution.variant,
            provider: resolution.provider,
            values: resolution.values,
            trace: resolution.trace,
            require_plural_arm_count: resolution.require_plural_arm_count,
        }
    }
}

pub(super) fn dialogue_line(
    asset: AssetView<'_>,
    line_index: LineIndex,
    default_speaker: Option<SpeakerIndex>,
    locale: LocaleLookup<'_>,
) -> Result<DialogueLine, DialogueError> {
    let line = asset.line_at(line_index)?;
    let (text, source_text, plural) = if let (Some(plural), Some(authored_plural)) = (
        line.interpolation.plural_source_text,
        line.interpolation.authored_plural_source_text,
    ) {
        super::interpolation::localise_plural_text(
            line.id,
            super::interpolation::PluralSource {
                authored_singular: line.interpolation.singular.authored,
                authored_plural,
                decoded_singular: line.interpolation.singular.decoded,
                decoded_plural: plural,
            },
            line.interpolation.bindings,
            line.interpolation.mode,
            locale,
        )
        .map(|(text, source_text, plural)| (text, source_text, Some(plural)))?
    } else {
        let text = super::interpolation::localise_text(
            line.id,
            line.interpolation.singular.authored,
            TextDomain::Line,
            line.interpolation.bindings,
            line.interpolation.mode,
            locale,
        )?;
        (text, line.interpolation.singular.decoded.to_owned(), None)
    };

    Ok(DialogueLine {
        id: LineId::try_from(line.id)?,
        source_text,
        text,
        speaker: line
            .speaker
            .or(default_speaker)
            .map(|speaker| {
                SpeakerId::try_from(asset.speaker_at(speaker)?).map_err(DialogueError::from)
            })
            .transpose()?,
        metadata: metadata(asset, line.metadata)?,
        plural,
    })
}

pub(super) fn dialogue_choice(
    asset: AssetView<'_>,
    choice: &ChoiceView<'_>,
    availability: ChoiceAvailability,
    locale: LocaleLookup<'_>,
) -> Result<DialogueChoice, DialogueError> {
    let text = super::interpolation::localise_text(
        choice.id,
        choice.interpolation.singular.authored,
        TextDomain::Choice,
        choice.interpolation.bindings,
        choice.interpolation.mode,
        locale,
    )?;

    Ok(DialogueChoice {
        id: ChoiceId::try_from(choice.id)?,
        source_text: choice.interpolation.singular.decoded.to_owned(),
        text,
        metadata: metadata(asset, choice.metadata)?,
        availability,
        echo: choice_echo(choice.echo)?,
    })
}

pub(crate) fn dialogue_effect_request(
    asset: AssetView<'_>,
    effect: EffectView<'_>,
) -> Result<DialogueEffectRequest, DialogueError> {
    Ok(DialogueEffectRequest {
        id: EffectId::try_from(effect.id)?,
        mode: effect.mode,
        function: effect.function.to_owned(),
        args: arguments(effect.args)?,
        source_span: asset.source_span(effect.source_map)?,
    })
}

pub(super) fn arguments(args: Arguments<'_>) -> Result<Vec<DialogueArgument>, DialogueError> {
    collect_output(
        args.iter()
            .map(|arg| Ok(ConditionArgument::from(arg?).into())),
    )
}

// Collecting through Result loses the exact size of the validated row window.
fn collect_output<T>(
    items: impl ExactSizeIterator<Item = Result<T, DialogueError>>,
) -> Result<Vec<T>, DialogueError> {
    let mut output = Vec::with_capacity(items.len());
    for item in items {
        output.push(item?);
    }
    Ok(output)
}

fn choice_echo(echo: EchoView<'_>) -> Result<ChoiceEchoMode, DialogueError> {
    Ok(match echo {
        EchoView::None => ChoiceEchoMode::None,
        EchoView::SelectedText => ChoiceEchoMode::SelectedText,
        EchoView::ExplicitLine(line_id) => ChoiceEchoMode::ExplicitLine(LineId::try_from(line_id)?),
    })
}

fn metadata(
    asset: AssetView<'_>,
    range: MetadataRange,
) -> Result<Vec<recite_core::MetadataEntry>, DialogueError> {
    let count = asset.metadata_entries(range)?.len();
    let start = range.start.as_u32() as usize;
    collect_output((start..start + count).map(|index| {
        let row = u32::try_from(index).map_err(|_| DialogueReadError::Index {
            table: "metadata",
            index,
        })?;
        let entry = asset.dialogue().metadata_entry(MetadataIndex::new(row))?;
        Ok(recite_core::MetadataEntry {
            key: entry.key.to_owned(),
            value: match entry.value {
                MetadataValueView::Scalar(value) => Value::Scalar(value.into()),
                MetadataValueView::Array(values) => Value::Array(collect_output(
                    values.iter().map(|value| Ok(value?.into())),
                )?),
            },
            source_span: entry
                .source_map
                .map(|index| asset.source_span(index))
                .transpose()?,
            key_span: None,
            value_span: None,
        })
    }))
}
