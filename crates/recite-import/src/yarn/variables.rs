//! What Yarn's variables are called, and the values they're given.
use std::collections::BTreeMap;

use recite_core::ast::InterpolationType;

use super::expression::{self, Asks, Expression, Literal, literal};
use super::scan::string_len;
use super::syntax::{Script, Statement, StatementKind};
use super::text::{self, Tags, Text, placeholder};
use crate::VariableValue;

/// The names variables have in Recite.
#[derive(Default)]
pub(super) struct Names {
    /// Each name with its variable.
    variables: BTreeMap<String, String>,
}

impl Names {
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
                "`${holder}` and `${variable}` would both be `{name}` in Recite."
            ));
        }
        Ok(name)
    }
}

/// The type of each variable that a script gives a value or compares with one.
pub(super) type Types = BTreeMap<String, InterpolationType>;

/// A plural's count is a whole number unless something in `scripts` says otherwise.
pub(super) fn types(scripts: &[Script<'_>], tags: &Tags<'_>) -> Types {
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
        if let StatementKind::Declare(declaration) = statement.kind
            && let Some((variable, value)) = parts(declaration)
        {
            note(variable, &value);
        }
    });
    visit(scripts, &mut |statement| {
        if let StatementKind::Set(source) = statement.kind {
            match assignment(source) {
                Ok((variable, Assignment::Set(value))) => note(variable, &value),
                Ok((variable, Assignment::Change(amount))) => {
                    note(variable, &Literal::Number(amount));
                }
                Err(_) => {}
            }
        }
    });
    conditions(scripts, &mut |condition| {
        condition.visit(&mut |part| {
            if let Expression::Variable(question) = part {
                match &question.asks {
                    Asks::IsTrue => note(question.variable, &Literal::Boolean(true)),
                    Asks::Compares(_, value) => note(question.variable, value),
                }
            }
        });
    });
    visit(scripts, &mut |statement| {
        if let StatementKind::Line(said) = &statement.kind
            && said.text.contains("[plural")
            && let Ok(Text {
                plural: Some(plural),
                ..
            }) = text::read(said.text, tags)
        {
            let count = types.entry(plural.count);
            count.or_insert(InterpolationType::Integer);
        }
    });
    types
}

/// The value each declared variable starts with.
pub(super) fn starting_values(scripts: &[Script<'_>]) -> BTreeMap<String, VariableValue> {
    let mut values = BTreeMap::new();
    visit(scripts, &mut |statement| {
        if let StatementKind::Declare(declaration) = statement.kind
            && let Some((variable, value)) = parts(declaration)
        {
            let value = match value {
                Literal::Text(text) => VariableValue::Text(text.to_owned()),
                Literal::Boolean(value) => VariableValue::Boolean(value),
                Literal::Number(number) => number
                    .parse()
                    .map_or_else(|_| VariableValue::Float(number), VariableValue::Integer),
            };
            values.insert(variable.to_owned(), value);
        }
    });
    values
}

/// Calls `visitor` with every statement in `scripts`.
pub(super) fn visit<'a>(scripts: &[Script<'a>], visitor: &mut impl FnMut(&Statement<'a>)) {
    for node in scripts.iter().flat_map(|script| &script.nodes) {
        Statement::visit(&node.body, visitor);
    }
}

/// Calls `visitor` with every condition in `scripts` that can be read.
pub(super) fn conditions<'a>(scripts: &[Script<'a>], visitor: &mut impl FnMut(&Expression<'a>)) {
    let mut read = |source: Option<&'a str>| {
        if let Some(Ok(condition)) = source.map(expression::parse) {
            visitor(&condition);
        }
    };
    visit(scripts, &mut |statement| match &statement.kind {
        StatementKind::If(branches) => {
            for branch in branches {
                read(branch.condition);
            }
        }
        StatementKind::Options(choices) => {
            for choice in choices {
                read(choice.said.condition);
            }
        }
        _ => {}
    });
}

pub(super) enum Assignment<'a> {
    Set(Literal<'a>),
    /// Adds a number, which can be negative.
    Change(String),
}

/// The variable that a `<<set>>` changes, and what it does to it.
pub(super) fn assignment(source: &str) -> Result<(&str, Assignment<'_>), String> {
    let unreadable = || {
        format!(
            "Recite can't work out `{source}`. It can give a variable a value, add to it or take \
             away from it."
        )
    };
    let rest = source.trim().strip_prefix('$').ok_or_else(unreadable)?;
    let name_len = rest
        .find(|character: char| !(character == '_' || character.is_alphanumeric()))
        .ok_or_else(unreadable)?;
    let (variable, rest) = rest.split_at(name_len);
    let rest = rest.trim_start();
    let amount = |value: &str| match literal(value) {
        Some(Literal::Number(number)) => Some(number),
        _ => None,
    };
    let assignment = if let Some(value) = rest.strip_prefix("+=") {
        amount(value).map(Assignment::Change)
    } else if let Some(value) = rest.strip_prefix("-=") {
        amount(value).map(|number| Assignment::Change(negative(&number)))
    } else if let Some(value) = rest.strip_prefix('=').or(rest.strip_prefix("to ")) {
        literal(value)
            .map(Assignment::Set)
            .or_else(|| expression::change(variable, value).map(Assignment::Change))
    } else {
        None
    };
    Ok((variable, assignment.ok_or_else(unreadable)?))
}

fn negative(number: &str) -> String {
    number
        .strip_prefix('-')
        .map_or_else(|| format!("-{number}"), str::to_owned)
}

/// What the game has to do for a declaration, when the variable starts as something other than
/// nothing. Fails when Recite can't tell what it starts as.
pub(super) fn starting_value(declaration: &str) -> Result<Option<String>, String> {
    let Some((name, value)) = parts(declaration) else {
        return Err(format!("`<<declare {declaration}>>` is left out."));
    };
    let shown = match value {
        Literal::Text("") | Literal::Boolean(false) => return Ok(None),
        Literal::Text(text) => format!("\"{text}\""),
        Literal::Boolean(value) => value.to_string(),
        Literal::Number(number) if number.parse() == Ok(0.0) => return Ok(None),
        Literal::Number(number) => number,
    };
    Ok(Some(format!(
        "`${name}` starts as `{shown}` in Yarn Spinner. Your game has to do that now."
    )))
}

/// A declaration's variable and its first value.
fn parts(declaration: &str) -> Option<(&str, Literal<'_>)> {
    let rest = declaration.trim().strip_prefix('$')?;
    let name_len = rest.find(|character: char| character.is_whitespace() || character == '=')?;
    let (name, rest) = rest.split_at(name_len);
    let rest = rest.trim_start();
    let value = rest.strip_prefix('=').or(rest.strip_prefix("to "))?.trim();
    let value_len = if value.starts_with('"') {
        string_len(value)
    } else {
        value.find(" as ").unwrap_or(value.len())
    };
    Some((name, literal(&value[..value_len])?))
}
