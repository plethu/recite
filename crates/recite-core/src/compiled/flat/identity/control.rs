use serde::Serialize;

use crate::compiled::messagepack::encode::{
    TableRows,
    tags::values::{Condition, MsgConditionCall},
    tags::{MsgArgument, MsgScalarValue},
};

use super::super::{
    argument::{ArgumentView, Arguments},
    condition::{Children, Conditions, NodeView},
    scalar::ScalarView,
};

pub(super) struct Project<T, E>(pub(super) Result<T, E>);

impl<T: Serialize, E: std::fmt::Debug> Serialize for Project<T, E> {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.0
            .as_ref()
            .map_err(|error| serde::ser::Error::custom(format_args!("{error:?}")))?
            .serialize(serializer)
    }
}

pub(super) fn scalar(value: ScalarView<'_>) -> MsgScalarValue<'_> {
    match value {
        ScalarView::String(value) => MsgScalarValue::String(value),
        ScalarView::Integer(value) => MsgScalarValue::Integer(value),
        ScalarView::Float(value) => MsgScalarValue::Float(value),
        ScalarView::Boolean(value) => MsgScalarValue::Boolean(value),
    }
}

pub(super) fn arguments<'a>(args: &Arguments<'a>) -> impl Serialize + use<'a> {
    TableRows(args.iter().map(|argument| {
        Project(argument.map(|value| match value {
            ArgumentView::Identifier(value) => MsgArgument::Identifier(value),
            ArgumentView::Value(value) => MsgArgument::Value(scalar(value)),
        }))
    }))
}

#[derive(Clone, Copy)]
pub(super) struct Expression<'s, 'a> {
    pub(super) forest: &'s Conditions<'a>,
    pub(super) node: ConditionNodeIndex,
}

#[derive(Clone, Copy)]
pub(super) struct ConditionNodeIndex(pub(super) u32);

impl Expression<'_, '_> {
    fn children<'a>(self, children: Children<'a>) -> impl Serialize {
        TableRows(children.map(move |node| Self {
            node: ConditionNodeIndex(node),
            ..self
        }))
    }
}

impl Serialize for Expression<'_, '_> {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let node = self
            .forest
            .node(self.node.0)
            .map_err(|error| serde::ser::Error::custom(format_args!("{error:?}")))?;
        let expression = match node {
            NodeView::Call(call) => Condition::Call(Call(self.forest, call)),
            NodeView::And(children) => Condition::And(self.children(children)),
            NodeView::Or(children) => Condition::Or(self.children(children)),
            NodeView::Not(node) => Condition::Not(Self {
                node: ConditionNodeIndex(node),
                ..*self
            }),
        };
        expression.serialize(serializer)
    }
}

pub(super) struct Call<'s, 'a>(pub(super) &'s Conditions<'a>, pub(super) u32);

impl Serialize for Call<'_, '_> {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let call = self
            .0
            .call(self.1)
            .map_err(|error| serde::ser::Error::custom(format_args!("{error:?}")))?;
        MsgConditionCall(call.function, arguments(&call.args)).serialize(serializer)
    }
}
