use crate::compiled::{
    ChoiceIndex, CompiledAvailabilityReason, CompiledAvailabilityReasonArgBinding,
    CompiledAvailabilityReasonArgValue, CompiledChoice, CompiledChoiceEcho,
    CompiledConditionAvailabilityReason, CompiledInterpolationBinding, CompiledLine, LineIndex,
};

use super::super::{
    FlatAssetError, availability_reason::ReasonValueView, interpolation::Bindings, scene::Scene,
    text_rows::EchoView,
};
use super::{control, present, rows, scalar, typed};

fn bindings(bindings: &Bindings<'_>) -> Result<Vec<CompiledInterpolationBinding>, FlatAssetError> {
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

pub(super) fn lines(scene: &Scene<'_>) -> Result<Vec<CompiledLine>, FlatAssetError> {
    rows(scene.text.counts().lines, |ordinal| {
        let line = present(scene.text.line(LineIndex::new(ordinal)), "line row")?;
        let text = line.interpolation;
        Ok(CompiledLine {
            id: typed(line.id.try_into())?,
            source_text: text.singular.decoded.into(),
            authored_source_text: text.singular.authored.into(),
            plural_source_text: text.plural.map(|text| text.decoded.into()),
            authored_plural_source_text: text.plural.map(|text| text.authored.into()),
            interpolation_bindings: bindings(&text.bindings)?,
            interpolation_mode: text.mode,
            speaker: line.speaker,
            metadata: line.metadata,
            source_map: line.source_map,
        })
    })
}

pub(super) fn choices(scene: &Scene<'_>) -> Result<Vec<CompiledChoice>, FlatAssetError> {
    rows(scene.text.counts().choices, |ordinal| {
        let choice = present(scene.text.choice(ChoiceIndex::new(ordinal)), "choice row")?;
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
            interpolation_bindings: bindings(&text.bindings)?,
            interpolation_mode: text.mode,
            metadata: choice.metadata,
            availability_requirement: choice
                .availability_requirement
                .map(|root| control::expression(&scene.conditions, root))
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
        let mapping = present(
            scene.reasons.get_mapping(ordinal),
            "condition reason mapping row",
        )?;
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
    })
}
