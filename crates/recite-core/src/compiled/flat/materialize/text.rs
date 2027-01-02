use crate::compiled::{
    ChoiceIndex, CompiledAvailabilityReason, CompiledAvailabilityReasonArgBinding,
    CompiledAvailabilityReasonArgValue, CompiledChoice, CompiledChoiceEcho,
    CompiledConditionAvailabilityReason, CompiledInterpolationBinding, CompiledLine, LineIndex,
};

use super::super::{
    FlatAssetError,
    scene::Scene,
    views::{DialogueRef, EchoView, InterpolationBindings, MappingView, ReasonValueView},
};
use super::{control, present, rows, scalar, typed};

fn bindings(
    bindings: InterpolationBindings<'_>,
) -> Result<Vec<CompiledInterpolationBinding>, FlatAssetError> {
    bindings
        .iter()
        .map(|binding| {
            let binding = typed(binding)?;
            Ok(CompiledInterpolationBinding {
                name: binding.name.into(),
                value: binding.value.into(),
                value_type: binding.value_type,
            })
        })
        .collect()
}

pub(super) fn lines(
    dialogue: DialogueRef<'_>,
    count: u32,
) -> Result<Vec<CompiledLine>, FlatAssetError> {
    rows(count, |ordinal| {
        let line = typed(dialogue.line(LineIndex::new(ordinal)))?;
        let text = line.interpolation;
        Ok(CompiledLine {
            id: typed(line.id.try_into())?,
            source_text: text.singular.decoded.into(),
            authored_source_text: text.singular.authored.into(),
            plural_source_text: text.plural_source_text.map(str::to_owned),
            authored_plural_source_text: text.authored_plural_source_text.map(str::to_owned),
            interpolation_bindings: bindings(text.bindings)?,
            interpolation_mode: text.mode,
            speaker: line.speaker,
            metadata: line.metadata,
            source_map: line.source_map,
        })
    })
}

pub(super) fn choices(
    dialogue: DialogueRef<'_>,
    count: u32,
) -> Result<Vec<CompiledChoice>, FlatAssetError> {
    rows(count, |ordinal| {
        let choice = typed(dialogue.choice(ChoiceIndex::new(ordinal)))?;
        let text = choice.interpolation;
        let echo = match choice.echo {
            EchoView::None => CompiledChoiceEcho::None,
            EchoView::SelectedText => CompiledChoiceEcho::SelectedText,
            EchoView::ExplicitLine(id) => CompiledChoiceEcho::ExplicitLine(typed(id.try_into())?),
        };
        Ok(CompiledChoice {
            id: typed(choice.id.try_into())?,
            source_text: text.singular.decoded.into(),
            authored_source_text: text.singular.authored.into(),
            interpolation_bindings: bindings(text.bindings)?,
            interpolation_mode: text.mode,
            metadata: choice.metadata,
            availability_requirement: choice
                .availability_requirement
                .map(control::expression)
                .transpose()?,
            availability_requirement_source_text: choice
                .availability_requirement_source_text
                .map(str::to_owned),
            availability_reason_override: typed(
                choice
                    .availability_reason_override
                    .map(TryInto::try_into)
                    .transpose(),
            )?,
            target: choice.target,
            echo,
            source_map: choice.source_map,
        })
    })
}

pub(super) fn reasons(
    scene: &Scene<'_>,
) -> Result<Vec<CompiledAvailabilityReason>, FlatAssetError> {
    rows(scene.reasons.reason_count(), |ordinal| {
        let reason = present(scene.reasons.get_reason(ordinal), "availability reason row")?;
        Ok(CompiledAvailabilityReason {
            id: typed(reason.id.try_into())?,
            template: reason.template.into(),
        })
    })
}

pub(super) fn mappings(
    scene: &Scene<'_>,
) -> Result<Vec<CompiledConditionAvailabilityReason>, FlatAssetError> {
    rows(scene.reasons.mapping_count(), |ordinal| {
        let mapping = MappingView::from(present(
            scene.reasons.get_mapping(ordinal),
            "condition reason mapping row",
        )?);
        mapping_payload(mapping)
    })
}

pub(super) fn mapping_payload(
    mapping: MappingView<'_>,
) -> Result<CompiledConditionAvailabilityReason, FlatAssetError> {
    let args = mapping
        .args
        .iter()
        .map(|argument| -> Result<_, FlatAssetError> {
            let argument = typed(argument)?;
            let value = match argument.value {
                ReasonValueView::ConditionArg(index) => {
                    CompiledAvailabilityReasonArgValue::ConditionArg(index)
                }
                ReasonValueView::Literal(value) => {
                    CompiledAvailabilityReasonArgValue::Literal(scalar(value))
                }
            };
            Ok(CompiledAvailabilityReasonArgBinding {
                name: argument.name.into(),
                value,
            })
        })
        .collect::<Result<_, _>>()?;
    Ok(CompiledConditionAvailabilityReason {
        function: mapping.function.into(),
        reason: typed(mapping.reason.try_into())?,
        args,
    })
}
