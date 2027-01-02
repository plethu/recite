use std::fmt;

use recite_core::compiled::{
    CompiledArgument,
    views::{ArgumentView, Arguments, ScalarView},
};

use super::query_row;
use crate::DialogueArgument;

/// Borrowed condition arguments that preserve identifiers separately from strings.
#[derive(Clone, Copy)]
pub struct ConditionArguments<'a> {
    pub(super) arguments: Arguments<'a>,
}

impl fmt::Debug for ConditionArguments<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_list().entries(self.iter()).finish()
    }
}

impl<'a> ConditionArguments<'a> {
    #[must_use]
    pub fn len(&self) -> usize {
        self.arguments.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.arguments.is_empty()
    }

    pub fn iter(&self) -> impl Iterator<Item = ConditionArgument<'a>> {
        (*self).into_iter()
    }
}

impl PartialEq for ConditionArguments<'_> {
    fn eq(&self, other: &Self) -> bool {
        self.iter().eq(other.iter())
    }
}

impl<'a> IntoIterator for ConditionArguments<'a> {
    type IntoIter = ConditionArgumentIter<'a>;
    type Item = ConditionArgument<'a>;

    fn into_iter(self) -> Self::IntoIter {
        ConditionArgumentIter {
            arguments: self.arguments,
            position: 0,
        }
    }
}

pub struct ConditionArgumentIter<'a> {
    arguments: Arguments<'a>,
    position: usize,
}

impl<'a> Iterator for ConditionArgumentIter<'a> {
    type Item = ConditionArgument<'a>;

    fn next(&mut self) -> Option<Self::Item> {
        if self.position == self.arguments.len() {
            return None;
        }
        let argument = query_row(self.arguments.get(self.position));
        self.position += 1;
        Some(argument.into())
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        let remaining = self.arguments.len() - self.position;
        (remaining, Some(remaining))
    }
}

/// One borrowed condition argument visible to the host context.
///
/// This is the borrowed view of [`DialogueArgument`]; tools also use it to
/// display effect and reason arguments without cloning them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ConditionArgument<'a> {
    Identifier(&'a str),
    String(&'a str),
    Integer(i64),
    Float(f64),
    Boolean(bool),
}

impl<'a> From<&'a DialogueArgument> for ConditionArgument<'a> {
    fn from(argument: &'a DialogueArgument) -> Self {
        match argument {
            DialogueArgument::Identifier(value) => Self::Identifier(value),
            DialogueArgument::String(value) => Self::String(value),
            DialogueArgument::Integer(value) => Self::Integer(*value),
            DialogueArgument::Float(value) => Self::Float(*value),
            DialogueArgument::Boolean(value) => Self::Boolean(*value),
        }
    }
}

impl From<ConditionArgument<'_>> for DialogueArgument {
    fn from(argument: ConditionArgument<'_>) -> Self {
        match argument {
            ConditionArgument::Identifier(value) => Self::Identifier(value.to_owned()),
            ConditionArgument::String(value) => Self::String(value.to_owned()),
            ConditionArgument::Integer(value) => Self::Integer(value),
            ConditionArgument::Float(value) => Self::Float(value),
            ConditionArgument::Boolean(value) => Self::Boolean(value),
        }
    }
}

impl<'a> From<&'a CompiledArgument> for ConditionArgument<'a> {
    fn from(argument: &'a CompiledArgument) -> Self {
        Self::from(ArgumentView::from(argument))
    }
}

impl<'a> From<ArgumentView<'a>> for ConditionArgument<'a> {
    fn from(argument: ArgumentView<'a>) -> Self {
        match argument {
            ArgumentView::Identifier(value) => Self::Identifier(value),
            ArgumentView::Value(value) => value.into(),
        }
    }
}

impl<'a> From<ScalarView<'a>> for ConditionArgument<'a> {
    fn from(value: ScalarView<'a>) -> Self {
        match value {
            ScalarView::String(value) => Self::String(value),
            ScalarView::Integer(value) => Self::Integer(value),
            ScalarView::Float(value) => Self::Float(value),
            ScalarView::Boolean(value) => Self::Boolean(value),
        }
    }
}
