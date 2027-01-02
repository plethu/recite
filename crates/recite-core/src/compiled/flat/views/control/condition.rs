use crate::compiled::{
    CompiledConditionCall, CompiledConditionExpression, MAX_COMPILED_CONDITION_DEPTH,
};

use super::super::super::condition::{Children, Conditions, NodeView, RootView};
use super::super::{Arguments, DialogueReadError, Read};

#[derive(Clone, Copy, Debug)]
pub struct CallView<'a> {
    pub function: &'a str,
    pub args: Arguments<'a>,
}

impl<'a> CallView<'a> {
    pub(super) fn owned(call: &'a CompiledConditionCall) -> Self {
        Self {
            function: &call.function,
            args: Arguments::owned(&call.args),
        }
    }

    pub(super) fn flat(forest: &'a Conditions<'a>, ordinal: u32) -> Read<Self> {
        let call = forest
            .call(ordinal)
            .map_err(|_| DialogueReadError::InvalidRow("condition call"))?;
        Ok(Self {
            function: call.function,
            args: Arguments::flat(call.args),
        })
    }
}

/// A condition node that can be inspected without traversing its descendants.
#[derive(Clone, Copy)]
pub struct ConditionRef<'a>(ConditionStorage<'a>);

#[derive(Clone, Copy)]
enum ConditionStorage<'a> {
    Owned {
        expression: &'a CompiledConditionExpression,
        depth: usize,
    },
    Flat(&'a Conditions<'a>, u32),
}

#[derive(Clone, Copy, Debug)]
pub enum ConditionView<'a> {
    Call(CallView<'a>),
    And(ConditionChildren<'a>),
    Or(ConditionChildren<'a>),
    Not(ConditionRef<'a>),
}

/// Copyable sibling cursor. Each step skips a flat child's entire encoded subtree.
#[derive(Clone, Copy)]
pub struct ConditionChildren<'a>(ChildStorage<'a>);

#[derive(Clone, Copy)]
enum ChildStorage<'a> {
    Owned {
        expressions: &'a [CompiledConditionExpression],
        depth: usize,
    },
    Flat(&'a Conditions<'a>, Children<'a>),
}

impl std::fmt::Debug for ConditionRef<'_> {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("ConditionRef")
            .finish_non_exhaustive()
    }
}

impl std::fmt::Debug for ConditionChildren<'_> {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("ConditionChildren")
            .field("len", &self.len())
            .finish_non_exhaustive()
    }
}

impl<'a> Iterator for ConditionChildren<'a> {
    type Item = ConditionRef<'a>;

    fn next(&mut self) -> Option<Self::Item> {
        match &mut self.0 {
            ChildStorage::Owned { expressions, depth } => {
                let (first, rest) = expressions.split_first()?;
                *expressions = rest;
                Some(ConditionRef(ConditionStorage::Owned {
                    expression: first,
                    depth: *depth,
                }))
            }
            ChildStorage::Flat(forest, children) => Some(ConditionRef(ConditionStorage::Flat(
                forest,
                children.next()?,
            ))),
        }
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        let len = match self.0 {
            ChildStorage::Owned { expressions, .. } => expressions.len(),
            ChildStorage::Flat(_, children) => children.len(),
        };
        (len, Some(len))
    }
}

impl ExactSizeIterator for ConditionChildren<'_> {}

impl<'a> ConditionRef<'a> {
    pub(in super::super) fn owned(expression: &'a CompiledConditionExpression) -> Self {
        Self(ConditionStorage::Owned {
            expression,
            depth: 0,
        })
    }

    pub(in super::super) fn flat(forest: &'a Conditions<'a>, root: u32) -> Read<Self> {
        match forest.root(root) {
            Ok(RootView::Expression(node)) => Ok(Self(ConditionStorage::Flat(forest, node))),
            _ => Err(DialogueReadError::InvalidRow("condition expression root")),
        }
    }

    pub fn view(self) -> Read<ConditionView<'a>> {
        match self.0 {
            ConditionStorage::Flat(forest, node) => {
                let node = forest
                    .node(node)
                    .map_err(|_| DialogueReadError::InvalidRow("condition"))?;
                Ok(match node {
                    NodeView::Call(ordinal) => {
                        ConditionView::Call(CallView::flat(forest, ordinal)?)
                    }
                    NodeView::And(children) => {
                        ConditionView::And(ConditionChildren(ChildStorage::Flat(forest, children)))
                    }
                    NodeView::Or(children) => {
                        ConditionView::Or(ConditionChildren(ChildStorage::Flat(forest, children)))
                    }
                    NodeView::Not(child) => {
                        ConditionView::Not(Self(ConditionStorage::Flat(forest, child)))
                    }
                })
            }
            ConditionStorage::Owned { expression, depth } => Self::owned_node(expression, depth),
        }
    }

    fn owned_node(
        expression: &'a CompiledConditionExpression,
        depth: usize,
    ) -> Read<ConditionView<'a>> {
        if depth > MAX_COMPILED_CONDITION_DEPTH {
            return Err(DialogueReadError::InvalidRow("condition depth"));
        }
        let children = |items: &'a [CompiledConditionExpression]| {
            ConditionChildren(ChildStorage::Owned {
                expressions: items,
                depth: depth + 1,
            })
        };
        use CompiledConditionExpression::{And, Call, Not, Or};
        Ok(match expression {
            Call(call) => ConditionView::Call(CallView::owned(call)),
            And(items) => ConditionView::And(children(items)),
            Or(items) => ConditionView::Or(children(items)),
            Not(child) => ConditionView::Not(Self(ConditionStorage::Owned {
                expression: child,
                depth: depth + 1,
            })),
        })
    }
}
