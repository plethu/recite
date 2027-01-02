use std::ops::Range;

use crate::{
    ScalarValue,
    compiled::{
        CompiledArgument, CompiledAvailabilityReasonArgBinding, CompiledAvailabilityReasonArgValue,
        CompiledInterpolationBinding, TableRange,
    },
};

use super::super::{argument, availability_reason, interpolation, metadata};
use super::{
    ArgumentView, DialogueReadError, DialogueRef, InterpolationBindingView, Read,
    ReasonBindingView, ReasonValueView, ScalarView, at, ordinal,
};

/// A checked, repeatable window into a dialogue table. Indices are relative to this window.
#[derive(Debug)]
pub struct Rows<'a, T> {
    dialogue: DialogueRef<'a>,
    start: usize,
    len: usize,
    table: &'static str,
    row: fn(DialogueRef<'a>, u32) -> Read<T>,
}

impl<T> Copy for Rows<'_, T> {}

impl<T> Clone for Rows<'_, T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<'a, T> Rows<'a, T> {
    pub(super) fn new(
        dialogue: DialogueRef<'a>,
        table: &'static str,
        bounds: Range<usize>,
        row: fn(DialogueRef<'a>, u32) -> Read<T>,
    ) -> Self {
        Self {
            dialogue,
            start: bounds.start,
            len: bounds.len(),
            table,
            row,
        }
    }

    pub fn len(&self) -> usize {
        self.len
    }
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    pub fn get(&self, index: usize) -> Read<T> {
        if index >= self.len {
            return Err(DialogueReadError::Index {
                table: self.table,
                index,
            });
        }
        (self.row)(self.dialogue, ordinal(self.start + index, self.table)?)
    }

    pub fn iter(
        &self,
    ) -> impl ExactSizeIterator<Item = Read<T>> + DoubleEndedIterator + use<'a, T> {
        let rows = *self;
        (0..rows.len).map(move |index| rows.get(index))
    }
}

pub(super) fn bounds<I>(
    table: &'static str,
    table_len: usize,
    range: TableRange<I>,
    ordinal: impl FnOnce(I) -> u32,
) -> Read<Range<usize>> {
    let start = ordinal(range.start);
    let bad = || DialogueReadError::Range {
        table,
        start,
        len: range.len,
        table_len,
    };
    let first = usize::try_from(start).map_err(|_| bad())?;
    let len = usize::try_from(range.len).map_err(|_| bad())?;
    let end = first
        .checked_add(len)
        .filter(|end| *end <= table_len)
        .ok_or_else(bad)?;
    Ok(first..end)
}

// Each flat sequence already maps a contiguous slice, so nth skips directly to the row.
macro_rules! sequence {
    ($name:ident, $storage:ident, $item:ident, $owned:ty, $flat:ty, $table:literal, $project:expr) => {
        #[derive(Clone, Copy)]
        pub struct $name<'a>($storage<'a>);

        #[derive(Clone, Copy)]
        enum $storage<'a> {
            Owned(&'a [$owned]),
            Flat($flat),
        }

        impl std::fmt::Debug for $name<'_> {
            fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                formatter.debug_list().entries(self.iter()).finish()
            }
        }

        impl<'a> $name<'a> {
            pub(super) fn owned(items: &'a [$owned]) -> Self {
                Self($storage::Owned(items))
            }

            pub(super) fn flat(items: $flat) -> Self {
                Self($storage::Flat(items))
            }

            pub fn len(&self) -> usize {
                match self.0 {
                    $storage::Owned(items) => items.len(),
                    $storage::Flat(items) => items.iter().len(),
                }
            }

            pub fn is_empty(&self) -> bool {
                self.len() == 0
            }

            pub fn get(&self, index: usize) -> Read<$item<'a>> {
                match self.0 {
                    $storage::Owned(items) => at(items.get(index), $table, index).map($project),
                    $storage::Flat(items) => at(items.iter().nth(index), $table, index)?
                        .map_err(|_| DialogueReadError::InvalidRow($table)),
                }
            }

            pub fn iter(
                &self,
            ) -> impl ExactSizeIterator<Item = Read<$item<'a>>> + DoubleEndedIterator + use<'a>
            {
                self.serial_rows()
            }

            pub(in crate::compiled) fn serial_rows(
                self,
            ) -> impl ExactSizeIterator<Item = Read<$item<'a>>> + DoubleEndedIterator + Clone {
                (0..self.len()).map(move |index| self.get(index))
            }
        }
    };
}

sequence!(
    Arguments,
    ArgumentStorage,
    ArgumentView,
    CompiledArgument,
    argument::Arguments<'a>,
    "argument",
    ArgumentView::from
);
sequence!(
    Scalars,
    ScalarStorage,
    ScalarView,
    ScalarValue,
    metadata::ScalarArray<'a>,
    "scalar",
    scalar
);
sequence!(
    ReasonBindings,
    ReasonStorage,
    ReasonBindingView,
    CompiledAvailabilityReasonArgBinding,
    availability_reason::Bindings<'a>,
    "reason binding",
    |binding: &CompiledAvailabilityReasonArgBinding| ReasonBindingView {
        name: &binding.name,
        value: match &binding.value {
            CompiledAvailabilityReasonArgValue::ConditionArg(index) =>
                ReasonValueView::ConditionArg(*index),
            CompiledAvailabilityReasonArgValue::Literal(value) =>
                ReasonValueView::Literal(scalar(value)),
        },
    }
);
sequence!(
    InterpolationBindings,
    InterpolationStorage,
    InterpolationBindingView,
    CompiledInterpolationBinding,
    interpolation::Bindings<'a>,
    "interpolation binding",
    |binding: &CompiledInterpolationBinding| InterpolationBindingView {
        name: &binding.name,
        value: &binding.value,
        value_type: binding.value_type,
    }
);

pub(super) fn scalar(value: &ScalarValue) -> ScalarView<'_> {
    match value {
        ScalarValue::String(value) => ScalarView::String(value),
        ScalarValue::Integer(value) => ScalarView::Integer(*value),
        ScalarValue::Float(value) => ScalarView::Float(*value),
        ScalarValue::Boolean(value) => ScalarView::Boolean(*value),
    }
}

impl<'a> From<&'a CompiledArgument> for ArgumentView<'a> {
    fn from(arg: &'a CompiledArgument) -> Self {
        match arg {
            CompiledArgument::Identifier(value) => Self::Identifier(value),
            CompiledArgument::Value(value) => Self::Value(scalar(value)),
        }
    }
}

impl<'a> From<&'a [CompiledInterpolationBinding]> for InterpolationBindings<'a> {
    fn from(bindings: &'a [CompiledInterpolationBinding]) -> Self {
        Self::owned(bindings)
    }
}

impl From<ScalarView<'_>> for ScalarValue {
    #[inline]
    fn from(value: ScalarView<'_>) -> Self {
        match value {
            ScalarView::String(value) => Self::String(value.to_owned()),
            ScalarView::Integer(value) => Self::Integer(value),
            ScalarView::Float(value) => Self::Float(value),
            ScalarView::Boolean(value) => Self::Boolean(value),
        }
    }
}
