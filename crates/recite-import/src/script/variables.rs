//! What a script's variables are called, and the values they're given.
use crate::guidance::Advice;
use std::collections::BTreeMap;

use recite_core::ast::InterpolationType;

use super::Tool;
use super::expression::{Asks, Assignment, Expression, Literal};
use super::syntax::{Script, Statement, StatementKind};
use super::text::placeholder;
use crate::VariableValue;

/// The names variables have in Recite.
pub(super) struct Names {
    tool: &'static Tool,
    /// Each name with its variable.
    variables: BTreeMap<String, String>,
}

impl Names {
    pub(super) const fn new(tool: &'static Tool) -> Self {
        Self {
            tool,
            variables: BTreeMap::new(),
        }
    }

    /// Each name with its variable.
    pub(super) fn iter(&self) -> impl Iterator<Item = (&str, &str)> {
        let names = self.variables.iter();
        names.map(|(name, variable)| (name.as_str(), variable.as_str()))
    }

    /// What `variable` is called, or why it can't be shown.
    pub(super) fn name(&mut self, variable: &str) -> Result<String, String> {
        let name = placeholder(variable)?;
        let holder = self
            .variables
            .entry(name.clone())
            .or_insert_with(|| variable.to_owned());
        if holder != variable {
            return Err(format!(
                "{} and {} would both be `{name}` in Recite. Rename one of them.",
                self.tool.variable(holder),
                self.tool.variable(variable)
            ));
        }
        Ok(name)
    }
}

/// The type of each variable that a script gives a value or compares with one.
pub(super) type Types = BTreeMap<String, InterpolationType>;

/// A plural's count is a whole number unless something in `scripts` says otherwise.
pub(super) fn types(scripts: &[Script<'_>]) -> Types {
    let mut types = Types::new();
    let mut note = |variable: &str, value: &Literal<'_>| {
        let value_type = match value {
            Literal::Text(_) => InterpolationType::String,
            Literal::Boolean(_) => InterpolationType::Boolean,
            Literal::Number(number) if number.contains('.') => InterpolationType::Float,
            Literal::Number(_) => InterpolationType::Integer,
        };
        let known = types.entry(variable.to_owned()).or_insert(value_type);
        if (*known, value_type) == (InterpolationType::Integer, InterpolationType::Float) {
            *known = value_type;
        }
    };
    visit(scripts, &mut |statement| {
        if let StatementKind::Declare(Ok((variable, value))) = &statement.kind {
            note(variable, value);
        }
    });
    visit(scripts, &mut |statement| match &statement.kind {
        StatementKind::Set(Ok((variable, Assignment::Set(value)))) => note(variable, value),
        StatementKind::Set(Ok((variable, Assignment::Change(amount)))) => {
            note(variable, &Literal::Number(amount.clone()));
        }
        _ => {}
    });
    conditions(scripts, &mut |condition| {
        condition.visit(&mut |part| {
            if let Expression::Variable(question) = part {
                match &question.asks {
                    Asks::IsTrue => note(&question.variable, &Literal::Boolean(true)),
                    Asks::Compares(_, value) => note(&question.variable, value),
                }
            }
        });
    });
    visit(scripts, &mut |statement| {
        if let StatementKind::Line(said) = &statement.kind
            && let Ok(text) = &said.text
            && let Some(plural) = &text.plural
        {
            let count = types.entry(plural.count.clone());
            count.or_insert(InterpolationType::Integer);
        }
    });
    types
}

/// The value each declared variable starts with.
pub(super) fn starting_values(scripts: &[Script<'_>]) -> BTreeMap<String, VariableValue> {
    let mut values = BTreeMap::new();
    visit(scripts, &mut |statement| {
        if let StatementKind::Declare(Ok((variable, value))) = &statement.kind {
            let value = match value {
                Literal::Text(text) => VariableValue::Text(text.to_string()),
                Literal::Boolean(value) => VariableValue::Boolean(*value),
                Literal::Number(number) => number.parse().map_or_else(
                    |_| VariableValue::Float(number.clone()),
                    VariableValue::Integer,
                ),
            };
            values.insert(variable.to_string(), value);
        }
    });
    values
}

/// Calls `visitor` with every statement in `scripts`.
pub(crate) fn visit<'a>(scripts: &[Script<'a>], visitor: &mut impl FnMut(&Statement<'a>)) {
    for node in scripts.iter().flat_map(|script| &script.nodes) {
        Statement::visit(&node.body, visitor);
    }
}

/// Calls `visitor` with every condition in `scripts` that can be read.
pub(crate) fn conditions<'a>(scripts: &[Script<'a>], visitor: &mut impl FnMut(&Expression<'a>)) {
    let mut read = |condition: &Option<Result<Expression<'a>, Advice>>| {
        if let Some(Ok(condition)) = condition {
            visitor(condition);
        }
    };
    visit(scripts, &mut |statement| match &statement.kind {
        StatementKind::If(branches) => {
            for branch in branches {
                read(&branch.condition);
            }
        }
        StatementKind::Options(options) => {
            for choice in &options.choices {
                if let Ok(said) = &choice.said {
                    read(&said.condition);
                }
            }
        }
        _ => {}
    });
}

/// What the game has to do for a variable that starts as `value`, unless that's nothing.
pub(super) fn starting_value(tool: &Tool, variable: &str, value: &Literal<'_>) -> Option<String> {
    let shown = match value {
        Literal::Text(text) if text.is_empty() => return None,
        Literal::Boolean(false) => return None,
        Literal::Text(text) => format!("\"{text}\""),
        Literal::Boolean(value) => value.to_string(),
        Literal::Number(number) if number.parse() == Ok(0.0) => return None,
        Literal::Number(number) => number.clone(),
    };
    Some(format!(
        "{} starts as `{shown}` in {}. Your game has to do that now.",
        tool.variable(variable),
        tool.name
    ))
}
