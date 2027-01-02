use crate::compiled::MAX_COMPILED_CONDITION_DEPTH;
use crate::lexical::has_name_shape;

use super::argument::{ARGUMENT_WIDTH, ArgumentError, Arguments};
use super::effect::EFFECT_ID_INDEX_TABLE;
use super::strings::{BodyPool, StringBudget};
use super::{Envelope, EnvelopeError, Table, index, word};

mod encode;
#[cfg(test)]
mod tests;

#[cfg(test)]
pub(super) use encode::encode;
pub(super) use encode::{Root, encode_into, table_byte_lengths};

pub(super) const ROOT_TABLE: usize = EFFECT_ID_INDEX_TABLE + 1;
const NODE_TABLE: usize = ROOT_TABLE + 1;
const CALL_TABLE: usize = NODE_TABLE + 1;
pub(super) const ARGUMENT_TABLE: usize = CALL_TABLE + 1;
const NODE_WIDTH: u32 = 12;
const NODE_LEN: usize = NODE_WIDTH as usize;
const CALL_WIDTH: u32 = 16;
pub(super) const CONDITION_WIDTHS: [u32; 4] = [8, NODE_WIDTH, CALL_WIDTH, ARGUMENT_WIDTH];

const EXPRESSION_ROOT: u32 = 0;
const DIRECT_CALL_ROOT: u32 = 1;
const CALL: u32 = 0;
const AND: u32 = 1;
const OR: u32 = 2;
const NOT: u32 = 3;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum ConditionError {
    Table,
    Root,
    Node,
    Depth,
    Call,
    Function,
    ArgumentRange,
    StringBudget,
    Argument(ArgumentError),
    Envelope(EnvelopeError),
}

impl From<EnvelopeError> for ConditionError {
    fn from(error: EnvelopeError) -> Self {
        Self::Envelope(error)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum RootView {
    Expression(u32),
    DirectCall(u32),
}

#[derive(Debug)]
pub(super) enum NodeView<'a> {
    Call(u32),
    And(Children<'a>),
    Or(Children<'a>),
    Not(u32),
}

#[derive(Debug)]
pub(super) struct CallView<'a> {
    pub(super) function: &'a str,
    pub(super) args: Arguments<'a>,
}

#[derive(Debug)]
pub(super) struct Conditions<'a> {
    pool: BodyPool<'a>,
    roots: Table<'a>,
    nodes: Table<'a>,
    calls: Table<'a>,
    args: Arguments<'a>,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Children<'a> {
    rows: &'a [[u8; NODE_LEN]],
    next: u32,
    end: u32,
    remaining: usize,
}

impl Iterator for Children<'_> {
    type Item = u32;

    fn next(&mut self) -> Option<Self::Item> {
        let child = self.next;
        if child == self.end {
            return None;
        }
        let row = self.rows.get(index(child).ok()?)?;
        self.next = word(row, 4)?;
        self.remaining -= 1;
        Some(child)
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        (self.remaining, Some(self.remaining))
    }
}

impl ExactSizeIterator for Children<'_> {}

impl<'a> Conditions<'a> {
    pub(super) fn read(
        envelope: &Envelope<'a>,
        remaining: &mut StringBudget,
    ) -> Result<Self, ConditionError> {
        let [roots, nodes, calls, args] = [ROOT_TABLE, NODE_TABLE, CALL_TABLE, ARGUMENT_TABLE]
            .map(|ordinal| envelope.table(ordinal).ok_or(ConditionError::Table));
        let (roots, nodes, calls, args) = (roots?, nodes?, calls?, args?);
        if [
            roots.row_width,
            nodes.row_width,
            calls.row_width,
            args.row_width,
        ] != CONDITION_WIDTHS
        {
            return Err(ConditionError::Table);
        }

        let mut budget = *remaining;
        let conditions = Self {
            pool: envelope.body_pool(),
            roots,
            nodes,
            calls,
            args: Arguments::read(envelope, &args, &mut budget)
                .map_err(ConditionError::Argument)?,
        };
        conditions.validate_forest()?;
        conditions.validate_calls(args.row_count, &mut budget)?;
        *remaining = budget;
        Ok(conditions)
    }

    pub(super) fn len(&self) -> u32 {
        self.roots.row_count
    }

    pub(super) fn root(&self, ordinal: u32) -> Result<RootView, ConditionError> {
        match words(self.roots.row(ordinal)).ok_or(ConditionError::Root)? {
            [EXPRESSION_ROOT, node] => Ok(RootView::Expression(node)),
            [DIRECT_CALL_ROOT, call] => Ok(RootView::DirectCall(call)),
            _ => Err(ConditionError::Root),
        }
    }

    pub(super) fn node(&self, ordinal: u32) -> Result<NodeView<'a>, ConditionError> {
        let [tag, end, payload] = self.node_row(ordinal)?;
        let children = || -> Result<_, ConditionError> {
            Ok(Children {
                rows: self.nodes.rows.as_chunks::<NODE_LEN>().0,
                next: ordinal + 1,
                end,
                remaining: index(payload)?,
            })
        };
        match tag {
            CALL => Ok(NodeView::Call(payload)),
            AND => Ok(NodeView::And(children()?)),
            OR => Ok(NodeView::Or(children()?)),
            NOT => Ok(NodeView::Not(ordinal + 1)),
            _ => Err(ConditionError::Node),
        }
    }

    pub(super) fn call(&self, ordinal: u32) -> Result<CallView<'a>, ConditionError> {
        let [offset, len, start, count] = self.call_row(ordinal)?;
        let end = start
            .checked_add(count)
            .ok_or(ConditionError::ArgumentRange)?;
        Ok(CallView {
            function: self.function(offset, len)?,
            args: self
                .args
                .range(start..end)
                .ok_or(ConditionError::ArgumentRange)?,
        })
    }

    // Preorder rows store an exclusive subtree end and either a call ordinal or child count.
    fn node_row(&self, ordinal: u32) -> Result<[u32; 3], ConditionError> {
        words(self.nodes.row(ordinal)).ok_or(ConditionError::Node)
    }

    fn call_row(&self, ordinal: u32) -> Result<[u32; 4], ConditionError> {
        words(self.calls.row(ordinal)).ok_or(ConditionError::Call)
    }

    fn function(&self, offset: u32, len: u32) -> Result<&'a str, ConditionError> {
        self.pool.get(offset, len).ok_or(ConditionError::Function)
    }

    fn validate_forest(&self) -> Result<(), ConditionError> {
        let mut next_node = 0;
        let mut next_call = 0;
        for ordinal in 0..self.len() {
            match self.root(ordinal)? {
                RootView::Expression(node) if node == next_node => {
                    next_node = self.validate_tree(node, &mut next_call)?;
                }
                RootView::DirectCall(call) => self.consume_call(call, &mut next_call)?,
                RootView::Expression(_) => return Err(ConditionError::Root),
            }
        }
        if next_node != self.nodes.row_count || next_call != self.calls.row_count {
            return Err(ConditionError::Root);
        }
        Ok(())
    }

    fn validate_tree(&self, root: u32, next_call: &mut u32) -> Result<u32, ConditionError> {
        let [_, tree_end, _] = self.node_row(root)?;
        if tree_end <= root || tree_end > self.nodes.row_count {
            return Err(ConditionError::Node);
        }

        // Open ancestors track the expected child count and exact end of their subtree.
        let mut ancestors = [(0, 0); MAX_COMPILED_CONDITION_DEPTH + 1];
        let mut depth = 0;
        for ordinal in root..tree_end {
            if depth > MAX_COMPILED_CONDITION_DEPTH {
                return Err(ConditionError::Depth);
            }
            let [tag, end, payload] = self.node_row(ordinal)?;
            if end <= ordinal || end > tree_end {
                return Err(ConditionError::Node);
            }
            if depth != 0 {
                let (parent_end, remaining) = &mut ancestors[depth - 1];
                if end > *parent_end || *remaining == 0 {
                    return Err(ConditionError::Node);
                }
                *remaining -= 1;
            }
            match tag {
                CALL if end == ordinal + 1 => self.consume_call(payload, next_call)?,
                AND | OR | NOT if payload != 0 && (tag != NOT || payload == 1) => {
                    ancestors[depth] = (end, payload);
                    depth += 1;
                }
                _ => return Err(ConditionError::Node),
            }
            while depth != 0 && ancestors[depth - 1].0 == ordinal + 1 {
                if ancestors[depth - 1].1 != 0 {
                    return Err(ConditionError::Node);
                }
                depth -= 1;
            }
            if depth == 0 && ordinal + 1 != tree_end {
                return Err(ConditionError::Node);
            }
        }
        Ok(tree_end)
    }

    fn consume_call(&self, call: u32, next: &mut u32) -> Result<(), ConditionError> {
        if call != *next || call >= self.calls.row_count {
            return Err(ConditionError::Call);
        }
        *next += 1;
        Ok(())
    }

    fn validate_calls(
        &self,
        arg_count: u32,
        remaining: &mut StringBudget,
    ) -> Result<(), ConditionError> {
        let mut next = 0;
        for ordinal in 0..self.calls.row_count {
            let [offset, len, start, count] = self.call_row(ordinal)?;
            if start != next {
                return Err(ConditionError::ArgumentRange);
            }
            next = start
                .checked_add(count)
                .filter(|&end| end <= arg_count)
                .ok_or(ConditionError::ArgumentRange)?;
            let function = self.function(offset, len)?;
            remaining
                .charge(function)
                .ok_or(ConditionError::StringBudget)?;
            if !has_name_shape(function) {
                return Err(ConditionError::Function);
            }
        }
        if next != arg_count {
            return Err(ConditionError::ArgumentRange);
        }
        Ok(())
    }
}

fn words<const N: usize>(row: Option<&[u8]>) -> Option<[u32; N]> {
    let bytes: &[[u8; 4]; N] = row?.as_chunks::<4>().0.try_into().ok()?;
    Some(bytes.map(u32::from_le_bytes))
}
