use serde::Serialize;

use crate::compiled::{
    CompiledInterpolationMode, SpeakerIndex,
    messagepack::encode::{
        TableRows,
        root::MsgStatement,
        rows::{
            MsgChoice, MsgChoiceCurrent, MsgChoiceLegacy, MsgInterpolationBinding, MsgLine,
            MsgLineCurrent, MsgLineLegacy,
        },
        tables::{choice_range, match_arm_range, metadata_range, statement_range},
        tags::{MsgChoiceEcho, MsgDivertTarget, MsgStatementKind},
    },
};

use super::super::{
    condition::{ConditionError, Conditions, RootView},
    interpolation::Bindings,
    statements::{StatementKind, StatementView},
    text_rows::{ChoiceView, EchoView, LineView},
};
use super::control::{Call, Expression, Project};

fn bindings<'a>(bindings: &Bindings<'a>) -> impl Serialize + use<'a> {
    TableRows(bindings.iter().map(|binding| {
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
            bindings(&text.bindings),
            text.plural.map(|pair| pair.decoded),
            text.plural.map(|pair| pair.authored),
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

pub(super) fn choice<'s, 'a>(
    view: ChoiceView<'a>,
    forest: &'s Conditions<'a>,
) -> Result<impl Serialize + use<'s, 'a>, ConditionError> {
    let condition = view
        .availability_requirement
        .map(|root| expression(forest, root))
        .transpose()?;
    let text = view.interpolation;
    let echo = match view.echo {
        EchoView::None => MsgChoiceEcho::None,
        EchoView::SelectedText => MsgChoiceEcho::SelectedText,
        EchoView::ExplicitLine(id) => MsgChoiceEcho::ExplicitLine(id),
    };
    Ok(match text.mode {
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
            bindings(&text.bindings),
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
    })
}

pub(super) fn statement<'s, 'a>(
    view: StatementView,
    forest: &'s Conditions<'a>,
) -> Result<impl Serialize + use<'s, 'a>, ConditionError> {
    let kind = match view.kind {
        StatementKind::Line(index) => MsgStatementKind::Line(index.as_u32()),
        StatementKind::Prompt { line, choices } => {
            MsgStatementKind::Prompt(line.map(|line| line.as_u32()), choice_range(choices))
        }
        StatementKind::Divert(target) => MsgStatementKind::Divert(MsgDivertTarget(target)),
        StatementKind::If {
            root,
            then_statements,
            else_statements,
        } => MsgStatementKind::If(
            expression(forest, root)?,
            statement_range(then_statements),
            statement_range(else_statements),
        ),
        StatementKind::Match { root, arms } => {
            let RootView::DirectCall(call) = forest.root(root)? else {
                return Err(ConditionError::Root);
            };
            MsgStatementKind::Match(Call(forest, call), match_arm_range(arms))
        }
        StatementKind::Effect(effect) => MsgStatementKind::Effect(effect),
        StatementKind::End => MsgStatementKind::End,
    };
    Ok(MsgStatement(kind, view.source_map.as_u32()))
}

fn expression<'s, 'a>(
    forest: &'s Conditions<'a>,
    root: u32,
) -> Result<Expression<'s, 'a>, ConditionError> {
    let RootView::Expression(node) = forest.root(root)? else {
        return Err(ConditionError::Root);
    };
    Ok(Expression {
        forest,
        node: super::control::ConditionNodeIndex(node),
    })
}
