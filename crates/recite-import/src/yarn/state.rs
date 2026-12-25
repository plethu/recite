//! What a script asks about its variables and does to them, as conditions and effects.
//!
//! Recite's dialogue has no variables, so the game answers for them.
use std::collections::BTreeMap;

use recite_core::ast::InterpolationType;

use super::expression::{Asks, Expression, Literal, Question};
use super::syntax::{Script, StatementKind};
use super::variables::{self, Assignment, Names, Types};
use crate::names::TakenNames;

/// One thing a game does with a variable, which is a condition or an effect.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(super) enum Access {
    IsTrue,
    Is,
    Over,
    AtLeast,
    Under,
    AtMost,
    Set,
    Change,
}

impl Access {
    fn function(self, variable: &str) -> String {
        match self {
            Self::IsTrue => variable.to_owned(),
            Self::Is => format!("{variable}_is"),
            Self::Over => format!("{variable}_over"),
            Self::AtLeast => format!("{variable}_at_least"),
            Self::Under => format!("{variable}_under"),
            Self::AtMost => format!("{variable}_at_most"),
            Self::Set => format!("set_{variable}"),
            Self::Change => format!("change_{variable}"),
        }
    }
}

/// A condition or effect that stands for a variable.
#[derive(Debug)]
pub(super) struct Stated<'a> {
    pub(super) function: String,
    pub(super) value: Option<Literal<'a>>,
}

#[derive(Default)]
pub(super) struct State {
    types: Types,
    names: Names,
    functions: BTreeMap<(String, Access), String>,
    taken: TakenNames,
}

impl State {
    pub(super) fn new(scripts: &[Script<'_>]) -> Self {
        let mut taken = TakenNames::default();
        variables::visit(scripts, &mut |statement| {
            if let StatementKind::Command(command) = statement.kind
                && let Some(name) = command.split_whitespace().next()
            {
                taken.claim(name);
            }
        });
        variables::conditions(scripts, &mut |condition| {
            condition.visit(&mut |part| {
                if let Expression::Call(call) | Expression::Equals(call, _) = part {
                    taken.claim(call.function);
                }
            });
        });
        Self {
            types: variables::types(scripts),
            taken,
            ..Self::default()
        }
    }

    /// The type of `variable`, unless it's text.
    pub(super) fn shown_type(&self, variable: &str) -> Option<InterpolationType> {
        self.types
            .get(variable)
            .copied()
            .filter(|value_type| *value_type != InterpolationType::String)
    }

    /// What `variable` is called in Recite, or why it can't be called anything.
    pub(super) fn name(&mut self, variable: &str) -> Result<String, String> {
        self.names.name(variable)
    }

    pub(super) fn question<'a>(&mut self, question: &Question<'a>) -> Result<Stated<'a>, String> {
        let (access, value) = match &question.asks {
            Asks::IsTrue => (Access::IsTrue, None),
            Asks::Compares(access, value) => (*access, Some(value.clone())),
        };
        self.stated(question.variable, access, value)
    }

    pub(super) fn assignment<'a>(&mut self, source: &'a str) -> Result<Stated<'a>, String> {
        let (variable, assignment) = variables::assignment(source)?;
        let (access, value) = match assignment {
            Assignment::Set(value) => (Access::Set, value),
            Assignment::Change(amount) => (Access::Change, Literal::Number(amount)),
        };
        self.stated(variable, access, Some(value))
    }

    fn stated<'a>(
        &mut self,
        variable: &str,
        access: Access,
        value: Option<Literal<'a>>,
    ) -> Result<Stated<'a>, String> {
        let value_type = self.types.get(variable).copied();
        let fits = match (&value, value_type) {
            (None, value_type) => value_type == Some(InterpolationType::Boolean),
            (Some(value), Some(value_type)) => fits(value, value_type),
            (Some(_), None) => true,
        };
        if !fits {
            return Err(format!("`${variable}` is used as more than one type."));
        }
        let value = match value {
            // Recite reads a number with no decimal point as an integer.
            Some(Literal::Number(number))
                if value_type == Some(InterpolationType::Float) && !number.contains('.') =>
            {
                Some(Literal::Number(number + ".0"))
            }
            value => value,
        };
        let name = self.names.name(variable)?;
        let base = access.function(&name);
        let taken = &mut self.taken;
        let function = self
            .functions
            .entry((name, access))
            .or_insert_with(|| taken.claim_like(&base))
            .clone();
        Ok(Stated { function, value })
    }
}

fn fits(value: &Literal<'_>, value_type: InterpolationType) -> bool {
    match value {
        Literal::Text(_) => value_type == InterpolationType::String,
        Literal::Boolean(_) => value_type == InterpolationType::Boolean,
        Literal::Number(_) => matches!(
            value_type,
            InterpolationType::Integer | InterpolationType::Float
        ),
    }
}
