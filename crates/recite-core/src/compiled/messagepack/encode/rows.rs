use super::{
    Project, TableRows,
    tables::{choice_range, match_arm_range, metadata_range, statement_range},
    tags::{
        MsgStatementKind,
        values::{Call, Expression},
    },
};
use crate::compiled::{
    CompiledInterpolationMode, SpeakerIndex,
    views::{
        ChoiceView, EchoView, InterpolationBindings, LineView, StatementKindView, StatementView,
    },
};
use serde::Serialize;

use super::tables::MsgRange;
use super::tags::{MsgChoiceEcho, MsgDivertTarget};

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

#[derive(Serialize)]
pub(in crate::compiled) struct MsgInterpolationBinding<'a>(
    pub(in crate::compiled) &'a str,
    pub(in crate::compiled) &'a str,
    pub(in crate::compiled) &'static str,
);

fn bindings<'a>(bindings: InterpolationBindings<'a>) -> impl Serialize + use<'a> {
    TableRows(bindings.serial_rows().map(|binding| {
        Project(binding.map(|binding| {
            MsgInterpolationBinding(binding.name, binding.value, binding.value_type.spelling())
        }))
    }))
}

pub(super) fn line(view: LineView<'_>) -> impl Serialize + '_ {
    let text = view.interpolation;
    let speaker = view.speaker.map(SpeakerIndex::as_u32);
    match text.mode {
        CompiledInterpolationMode::Current => MsgLine::Current(MsgLineCurrent(
            view.id,
            text.singular.decoded,
            speaker,
            metadata_range(view.metadata),
            view.source_map.as_u32(),
            text.singular.authored,
            bindings(text.bindings),
            text.plural_source_text,
            text.authored_plural_source_text,
        )),
        CompiledInterpolationMode::Legacy => MsgLine::Legacy(MsgLineLegacy(
            view.id,
            text.singular.decoded,
            speaker,
            metadata_range(view.metadata),
            view.source_map.as_u32(),
        )),
    }
}

pub(super) fn choice(view: ChoiceView<'_>) -> impl Serialize + '_ {
    let condition = view.availability_requirement.map(Expression);
    let text = view.interpolation;
    let echo = match view.echo {
        EchoView::None => MsgChoiceEcho::None,
        EchoView::SelectedText => MsgChoiceEcho::SelectedText,
        EchoView::ExplicitLine(id) => MsgChoiceEcho::ExplicitLine(id),
    };
    match text.mode {
        CompiledInterpolationMode::Current => MsgChoice::Current(MsgChoiceCurrent(
            view.id,
            text.singular.decoded,
            metadata_range(view.metadata),
            condition,
            view.availability_requirement_source_text,
            view.availability_reason_override,
            MsgDivertTarget(view.target),
            echo,
            view.source_map.as_u32(),
            text.singular.authored,
            bindings(text.bindings),
        )),
        CompiledInterpolationMode::Legacy => MsgChoice::Legacy(MsgChoiceLegacy(
            view.id,
            text.singular.decoded,
            metadata_range(view.metadata),
            condition,
            view.availability_requirement_source_text,
            view.availability_reason_override,
            MsgDivertTarget(view.target),
            echo,
            view.source_map.as_u32(),
        )),
    }
}

pub(super) fn statement(view: StatementView<'_>) -> impl Serialize + '_ {
    let kind = match view.kind {
        StatementKindView::Line(index) => MsgStatementKind::Line(index.as_u32()),
        StatementKindView::Prompt { line, choices } => {
            MsgStatementKind::Prompt(line.map(|line| line.as_u32()), choice_range(choices))
        }
        StatementKindView::Divert(target) => MsgStatementKind::Divert(MsgDivertTarget(target)),
        StatementKindView::If {
            condition,
            then_statements,
            else_statements,
        } => MsgStatementKind::If(
            Expression(condition),
            statement_range(then_statements),
            statement_range(else_statements),
        ),
        StatementKindView::Match { scrutinee, arms } => {
            MsgStatementKind::Match(Call(scrutinee), match_arm_range(arms))
        }
        StatementKindView::Effect(effect) => MsgStatementKind::Effect(effect),
        StatementKindView::End => MsgStatementKind::End,
    };
    (kind, view.source_map.as_u32())
}
