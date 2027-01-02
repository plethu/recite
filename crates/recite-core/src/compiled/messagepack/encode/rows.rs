use crate::{
    compiled::CompiledChoice, compiled::CompiledInterpolationBinding,
    compiled::CompiledInterpolationMode, compiled::CompiledLine, compiled::SpeakerIndex,
};
use serde::Serialize;

use super::tags::{MsgChoiceEcho, MsgDivertTarget, OwnedExpression};
use super::{TableRows, tables::MsgRange};

#[derive(Serialize)]
pub(in crate::compiled) struct MsgLineCurrent<'a, B>(
    pub(in crate::compiled) &'a str,
    pub(in crate::compiled) &'a str,
    pub(in crate::compiled) Option<u32>,
    pub(in crate::compiled) MsgRange,
    pub(in crate::compiled) u32,
    pub(in crate::compiled) &'a str,
    pub(in crate::compiled) B,
    pub(in crate::compiled) Option<&'a str>,
    pub(in crate::compiled) Option<&'a str>,
);

#[derive(Serialize)]
pub(in crate::compiled) struct MsgLineLegacy<'a>(
    pub(in crate::compiled) &'a str,
    pub(in crate::compiled) &'a str,
    pub(in crate::compiled) Option<u32>,
    pub(in crate::compiled) MsgRange,
    pub(in crate::compiled) u32,
);

pub(in crate::compiled) enum MsgLine<'a, B> {
    Current(MsgLineCurrent<'a, B>),
    Legacy(MsgLineLegacy<'a>),
}

impl<B: Serialize> Serialize for MsgLine<'_, B> {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        match self {
            Self::Current(line) => line.serialize(serializer),
            Self::Legacy(line) => line.serialize(serializer),
        }
    }
}

pub(super) fn owned_line(line: &CompiledLine) -> impl Serialize + '_ {
    match line.interpolation_mode {
        CompiledInterpolationMode::Current => MsgLine::Current(MsgLineCurrent(
            line.id.as_str(),
            line.source_text.as_str(),
            line.speaker.map(SpeakerIndex::as_u32),
            super::tables::metadata_range(line.metadata),
            line.source_map.as_u32(),
            line.authored_source_text.as_str(),
            TableRows(
                line.interpolation_bindings
                    .iter()
                    .map(MsgInterpolationBinding::from),
            ),
            line.plural_source_text.as_deref(),
            line.authored_plural_source_text.as_deref(),
        )),
        CompiledInterpolationMode::Legacy => MsgLine::Legacy(MsgLineLegacy(
            line.id.as_str(),
            line.source_text.as_str(),
            line.speaker.map(SpeakerIndex::as_u32),
            super::tables::metadata_range(line.metadata),
            line.source_map.as_u32(),
        )),
    }
}

#[derive(Serialize)]
pub(in crate::compiled) struct MsgChoiceCurrent<'a, E, B>(
    pub(in crate::compiled) &'a str,
    pub(in crate::compiled) &'a str,
    pub(in crate::compiled) MsgRange,
    pub(in crate::compiled) Option<E>,
    pub(in crate::compiled) Option<&'a str>,
    pub(in crate::compiled) Option<&'a str>,
    pub(in crate::compiled) MsgDivertTarget,
    pub(in crate::compiled) MsgChoiceEcho<'a>,
    pub(in crate::compiled) u32,
    pub(in crate::compiled) &'a str,
    pub(in crate::compiled) B,
);

#[derive(Serialize)]
pub(in crate::compiled) struct MsgChoiceLegacy<'a, E>(
    pub(in crate::compiled) &'a str,
    pub(in crate::compiled) &'a str,
    pub(in crate::compiled) MsgRange,
    pub(in crate::compiled) Option<E>,
    pub(in crate::compiled) Option<&'a str>,
    pub(in crate::compiled) Option<&'a str>,
    pub(in crate::compiled) MsgDivertTarget,
    pub(in crate::compiled) MsgChoiceEcho<'a>,
    pub(in crate::compiled) u32,
);

pub(in crate::compiled) enum MsgChoice<'a, E, B> {
    Current(MsgChoiceCurrent<'a, E, B>),
    Legacy(MsgChoiceLegacy<'a, E>),
}

impl<E: Serialize, B: Serialize> Serialize for MsgChoice<'_, E, B> {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        match self {
            Self::Current(choice) => choice.serialize(serializer),
            Self::Legacy(choice) => choice.serialize(serializer),
        }
    }
}

pub(super) fn owned_choice(choice: &CompiledChoice) -> impl Serialize + '_ {
    let current = || {
        MsgChoiceCurrent(
            choice.id.as_str(),
            choice.source_text.as_str(),
            super::tables::metadata_range(choice.metadata),
            choice
                .availability_requirement
                .as_ref()
                .map(OwnedExpression),
            choice.availability_requirement_source_text.as_deref(),
            choice
                .availability_reason_override
                .as_ref()
                .map(crate::AvailabilityReasonId::as_str),
            MsgDivertTarget(choice.target.clone()),
            MsgChoiceEcho::from(&choice.echo),
            choice.source_map.as_u32(),
            choice.authored_source_text.as_str(),
            TableRows(
                choice
                    .interpolation_bindings
                    .iter()
                    .map(MsgInterpolationBinding::from),
            ),
        )
    };
    match choice.interpolation_mode {
        CompiledInterpolationMode::Current => MsgChoice::Current(current()),
        CompiledInterpolationMode::Legacy => MsgChoice::Legacy(MsgChoiceLegacy(
            choice.id.as_str(),
            choice.source_text.as_str(),
            super::tables::metadata_range(choice.metadata),
            choice
                .availability_requirement
                .as_ref()
                .map(OwnedExpression),
            choice.availability_requirement_source_text.as_deref(),
            choice
                .availability_reason_override
                .as_ref()
                .map(crate::AvailabilityReasonId::as_str),
            MsgDivertTarget(choice.target.clone()),
            MsgChoiceEcho::from(&choice.echo),
            choice.source_map.as_u32(),
        )),
    }
}

#[derive(Serialize)]
pub(in crate::compiled) struct MsgInterpolationBinding<'a>(
    pub(in crate::compiled) &'a str,
    pub(in crate::compiled) &'a str,
    pub(in crate::compiled) &'static str,
);

impl<'a> From<&'a CompiledInterpolationBinding> for MsgInterpolationBinding<'a> {
    fn from(binding: &'a CompiledInterpolationBinding) -> Self {
        Self(&binding.name, &binding.value, binding.value_type.spelling())
    }
}
