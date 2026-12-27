//! What a script asks about its variables and does to them, as conditions and effects.
//!
//! Recite's dialogue has no variables, so the game answers for them.
use std::collections::{BTreeMap, BTreeSet};

use recite_core::ast::InterpolationType;

use super::Tool;
use super::expression::{Asks, Assignment, Expression, Literal, Question};
use super::syntax::{Script, StatementKind};
use super::variables::{self, Names, Types};
use crate::dialogue::File;
use crate::dialogue::visit::{Part, visit};
use crate::names::TakenNames;
use crate::{ImportedVariable, VariableAccess as Access, VariableFunction, VariableValue};

fn function(access: Access, variable: &str) -> String {
    match access {
        Access::IsTrue => variable.to_owned(),
        Access::Is => format!("{variable}_is"),
        Access::Over => format!("{variable}_over"),
        Access::AtLeast => format!("{variable}_at_least"),
        Access::Under => format!("{variable}_under"),
        Access::AtMost => format!("{variable}_at_most"),
        Access::Set => format!("set_{variable}"),
        Access::Change => format!("change_{variable}"),
    }
}

/// A condition or effect that stands for a variable.
#[derive(Debug)]
pub(super) struct Stated<'a> {
    pub(super) function: String,
    pub(super) value: Option<Literal<'a>>,
}

pub(super) struct State {
    tool: &'static Tool,
    types: Types,
    /// The first value of each variable that's declared.
    starts: BTreeMap<String, VariableValue>,
    names: Names,
    functions: BTreeMap<(String, Access), String>,
    taken: TakenNames,
}

impl State {
    pub(super) fn new(tool: &'static Tool, scripts: &[Script<'_>]) -> Self {
        let mut taken = TakenNames::default();
        variables::visit(scripts, &mut |statement| {
            if let StatementKind::Effect(effect) = &statement.kind {
                taken.claim(&effect.function);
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
            tool,
            types: variables::types(scripts),
            starts: variables::starting_values(scripts),
            names: Names::new(tool),
            functions: BTreeMap::new(),
            taken,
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

    /// What `variable` is called as the count of a plural, or why it can't be one.
    pub(super) fn count(&mut self, variable: &str) -> Result<String, String> {
        if self.types.get(variable) != Some(&InterpolationType::Integer) {
            return Err(format!(
                "{} isn't always a whole number. Use a whole-number variable for a plural's count.",
                self.tool.variable(variable)
            ));
        }
        self.name(variable)
    }

    pub(super) fn question<'a>(&mut self, question: &Question<'a>) -> Result<Stated<'a>, String> {
        let (access, value) = match &question.asks {
            Asks::IsTrue => (Access::IsTrue, None),
            Asks::Compares(access, value) => (*access, Some(value.clone())),
        };
        self.stated(&question.variable, access, value)
    }

    pub(super) fn assignment<'a>(
        &mut self,
        variable: &str,
        assignment: &Assignment<'a>,
    ) -> Result<Stated<'a>, String> {
        let (access, value) = match assignment {
            Assignment::Set(value) => (Access::Set, value.clone()),
            Assignment::Change(amount) => (Access::Change, Literal::Number(amount.clone())),
        };
        self.stated(variable, access, Some(value))
    }

    /// The effects that add to a variable.
    pub(super) fn amounts(&self) -> BTreeSet<&str> {
        self.functions
            .iter()
            .filter(|((_, access), _)| *access == Access::Change)
            .map(|(_, function)| function.as_str())
            .collect()
    }

    /// The variables that `files` show or ask about, and those with a starting value that passages
    /// left for the author mention.
    pub(super) fn variables(&mut self, files: &[File<'_>]) -> Vec<ImportedVariable> {
        let mut functions = BTreeSet::new();
        let mut inputs = BTreeSet::new();
        let mut left = BTreeSet::new();
        visit(files, &mut |part| match part {
            Part::Condition(call) | Part::Match(call, _) | Part::Effect(call) => {
                functions.insert(call.function.to_string());
            }
            Part::Placeholder(placeholder) => {
                inputs.insert(placeholder.input.to_string());
            }
            Part::Count(input) => {
                inputs.insert(input.to_owned());
            }
            Part::Todo(passage) => {
                let lines = passage.iter();
                left.extend(
                    lines
                        .flat_map(|line| mentioned(self.tool, line))
                        .map(str::to_owned),
                );
            }
            Part::Metadata(..) | Part::Speaker(_) | Part::Text(_) => {}
        });
        left.retain(|variable| self.starts.contains_key(variable));
        // A name that Recite can't have was reported where it was used.
        left.retain(|variable| self.names.name(variable).is_ok());
        self.names
            .iter()
            .map(|(name, original)| ImportedVariable {
                name: name.to_owned(),
                original_name: original.to_owned(),
                starting_value: self.start(original),
                is_shown: inputs.contains(name),
                functions: self
                    .functions
                    .iter()
                    .filter(|((variable, _), function)| {
                        variable == name && functions.contains(*function)
                    })
                    .map(|((_, access), function)| VariableFunction {
                        name: function.clone(),
                        access: *access,
                    })
                    .collect(),
            })
            .filter(|variable| {
                variable.is_shown
                    || !variable.functions.is_empty()
                    || left.contains(&variable.original_name)
            })
            .collect()
    }

    /// A variable with no declaration starts at nothing.
    fn start(&self, variable: &str) -> VariableValue {
        let value_type = self.types.get(variable).copied();
        match (self.starts.get(variable), value_type) {
            (Some(VariableValue::Integer(value)), Some(InterpolationType::Float)) => {
                VariableValue::Float(format!("{value}.0"))
            }
            (Some(value), _) => value.clone(),
            (None, Some(InterpolationType::Integer)) => VariableValue::Integer(0),
            (None, Some(InterpolationType::Float)) => VariableValue::Float("0.0".to_owned()),
            (None, Some(InterpolationType::Boolean)) => VariableValue::Boolean(false),
            (None, Some(InterpolationType::String) | None) => VariableValue::Text(String::new()),
        }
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
            return Err(format!(
                "{} has more than one type of value. Use it only for numbers, only for text, or \
                 only for `true` and `false`.",
                self.tool.variable(variable)
            ));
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
        let base = function(access, &name);
        let taken = &mut self.taken;
        let function = self
            .functions
            .entry((name, access))
            .or_insert_with(|| taken.claim_like(&base))
            .clone();
        Ok(Stated { function, value })
    }
}

/// The variables in a line of a script, and any other words when nothing marks a variable.
fn mentioned<'a>(tool: &Tool, line: &'a str) -> impl Iterator<Item = &'a str> {
    let is_marked = !tool.sigil.is_empty();
    let ends = |character: char| !(character.is_alphanumeric() || character == '_');
    let marked = is_marked.then(|| line.split(tool.sigil).skip(1));
    let words = (!is_marked).then(|| line.split(ends));
    marked
        .into_iter()
        .flatten()
        .map(move |rest| &rest[..rest.find(ends).unwrap_or(rest.len())])
        .chain(words.into_iter().flatten())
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
