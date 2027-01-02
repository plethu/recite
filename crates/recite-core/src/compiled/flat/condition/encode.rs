use std::slice;

use crate::compiled::{
    CompiledConditionCall, CompiledConditionExpression, MAX_COMPILED_CONDITION_DEPTH,
};
use crate::lexical::has_name_shape;

use super::super::row_writer::RowWriter;

use super::super::argument::{ARGUMENT_WIDTH, encode as encode_argument};
use super::super::strings::append_body_string;
use super::super::{EnvelopeError, add_size, index, row_bytes, wire_size};
use super::{
    AND, CALL, CALL_WIDTH, CONDITION_WIDTHS, ConditionError, DIRECT_CALL_ROOT, EXPRESSION_ROOT,
    NODE_WIDTH, NOT, OR,
};

#[derive(Clone, Copy)]
pub(in super::super) enum Root<'a> {
    Expression(&'a CompiledConditionExpression),
    DirectCall(&'a CompiledConditionCall),
}

pub(in super::super) fn table_byte_lengths(
    roots: &[Root<'_>],
) -> Result<[usize; 4], ConditionError> {
    let mut sizes = Sizes::default();
    let root_count = wire_size(roots.len())?;
    for root in roots {
        match root {
            Root::Expression(expression) => sizes.expression(expression, 0)?,
            Root::DirectCall(call) => sizes.call(call)?,
        }
    }
    let counts = [root_count, sizes.nodes, sizes.calls, sizes.args];
    let mut lengths = [0; 4];
    for ((length, count), width) in lengths.iter_mut().zip(counts).zip(CONDITION_WIDTHS) {
        *length = index(row_bytes(count, width)?)?;
    }
    Ok(lengths)
}

#[derive(Default)]
struct Sizes {
    nodes: u32,
    calls: u32,
    args: u32,
}

impl Sizes {
    fn expression(
        &mut self,
        expression: &CompiledConditionExpression,
        depth: usize,
    ) -> Result<(), ConditionError> {
        self.nodes = add_size(self.nodes, 1)?;
        match expression {
            CompiledConditionExpression::Call(call) => self.call(call),
            _ => {
                let (_, children) = group(expression, depth)?;
                for child in children {
                    self.expression(child, depth + 1)?;
                }
                Ok(())
            }
        }
    }

    fn call(&mut self, call: &CompiledConditionCall) -> Result<(), ConditionError> {
        self.calls = add_size(self.calls, 1)?;
        self.args = add_size(self.args, wire_size(call.args.len())?)?;
        Ok(())
    }
}

#[cfg(test)]
pub(in super::super) fn encode(
    roots: &[Root<'_>],
    pool: &mut String,
    pool_offset: u32,
) -> Result<[Vec<u8>; 4], ConditionError> {
    super::super::row_writer::test_rows(table_byte_lengths(roots)?, |rows| {
        encode_into(roots, pool, pool_offset, rows)
    })
}

pub(in super::super) fn encode_into(
    roots: &[Root<'_>],
    pool: &mut String,
    pool_offset: u32,
    tables: &mut [RowWriter<'_>; 4],
) -> Result<(), ConditionError> {
    let initial_len = pool.len();
    let [root_rows, node_rows, call_rows, arg_rows] = tables;
    let mut writer = Writer {
        root_rows,
        node_rows,
        call_rows,
        arg_rows,
        pool,
        pool_offset,
    };
    for &root in roots {
        if let Err(error) = writer.root(root) {
            writer.pool.truncate(initial_len);
            return Err(error);
        }
    }
    Ok(())
}

struct Writer<'a, 'table> {
    root_rows: &'a mut RowWriter<'table>,
    node_rows: &'a mut RowWriter<'table>,
    call_rows: &'a mut RowWriter<'table>,
    arg_rows: &'a mut RowWriter<'table>,
    pool: &'a mut String,
    pool_offset: u32,
}

impl Writer<'_, '_> {
    fn root(&mut self, root: Root<'_>) -> Result<(), ConditionError> {
        let (tag, target) = match root {
            Root::Expression(expression) => (EXPRESSION_ROOT, self.expression(expression, 0)?),
            Root::DirectCall(call) => (DIRECT_CALL_ROOT, self.call(call)?),
        };
        append_words(self.root_rows, [tag, target])?;
        Ok(())
    }

    fn expression(
        &mut self,
        expression: &CompiledConditionExpression,
        depth: usize,
    ) -> Result<u32, ConditionError> {
        let node = row_count(self.node_rows, NODE_WIDTH)?;
        match expression {
            CompiledConditionExpression::Call(call) => {
                let call = self.call(call)?;
                append_words(self.node_rows, [CALL, add_size(node, 1)?, call])?;
            }
            _ => {
                let (tag, children) = group(expression, depth)?;
                let start = self.node_rows.len();
                append_words(self.node_rows, [tag, 0, wire_size(children.len())?])?;
                for child in children {
                    self.expression(child, depth + 1)?;
                }
                let end = row_count(self.node_rows, NODE_WIDTH)?;
                self.node_rows[start + 4..start + 8].copy_from_slice(&end.to_le_bytes());
            }
        }
        Ok(node)
    }

    fn call(&mut self, call: &CompiledConditionCall) -> Result<u32, ConditionError> {
        if !has_name_shape(&call.function) {
            return Err(ConditionError::Function);
        }
        let ordinal = row_count(self.call_rows, CALL_WIDTH)?;
        let start = row_count(self.arg_rows, ARGUMENT_WIDTH)?;
        let count = wire_size(call.args.len())?;
        self.call_rows.extend_from_slice(&append_body_string(
            self.pool,
            self.pool_offset,
            &call.function,
        )?)?;
        append_words(self.call_rows, [start, count])?;
        for arg in &call.args {
            self.arg_rows.extend_from_slice(
                &encode_argument(arg, self.pool, self.pool_offset)
                    .map_err(ConditionError::Argument)?,
            )?;
        }
        Ok(ordinal)
    }
}

fn row_count(rows: &[u8], width: u32) -> Result<u32, EnvelopeError> {
    Ok(wire_size(rows.len())? / width)
}

fn group(
    expression: &CompiledConditionExpression,
    depth: usize,
) -> Result<(u32, &[CompiledConditionExpression]), ConditionError> {
    if depth >= MAX_COMPILED_CONDITION_DEPTH {
        return Err(ConditionError::Depth);
    }
    let (tag, children) = match expression {
        CompiledConditionExpression::And(children) => (AND, children.as_slice()),
        CompiledConditionExpression::Or(children) => (OR, children.as_slice()),
        CompiledConditionExpression::Not(child) => (NOT, slice::from_ref(child.as_ref())),
        CompiledConditionExpression::Call(_) => return Err(ConditionError::Node),
    };
    if children.is_empty() {
        return Err(ConditionError::Node);
    }
    Ok((tag, children))
}

fn append_words(
    rows: &mut RowWriter<'_>,
    words: impl IntoIterator<Item = u32>,
) -> Result<(), EnvelopeError> {
    for word in words {
        rows.extend_from_slice(&word.to_le_bytes())?;
    }
    Ok(())
}
