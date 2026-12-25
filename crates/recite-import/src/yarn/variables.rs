//! Yarn's variables, which a Recite game supplies.
use std::collections::BTreeMap;

use recite_core::ast::InterpolationType;

use super::expression::{Literal, literal};
use super::scan::string_len;
use super::syntax::{Script, Statement, StatementKind};
use super::text::placeholder;

/// The names variables have in Recite.
#[derive(Default)]
pub(super) struct Names {
    /// Each name with its variable.
    variables: BTreeMap<String, String>,
}

impl Names {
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

/// The type of each variable that `scripts` declare as something other than text.
pub(super) fn types(scripts: &[Script<'_>]) -> BTreeMap<String, InterpolationType> {
    let mut types = BTreeMap::new();
    for node in scripts.iter().flat_map(|script| &script.nodes) {
        Statement::visit(&node.body, &mut |statement| {
            let StatementKind::Declare(declaration) = statement.kind else {
                return;
            };
            let Some((name, value)) = parts(declaration) else {
                return;
            };
            let value_type = match value {
                Literal::Text(_) => return,
                Literal::Boolean(_) => InterpolationType::Boolean,
                Literal::Number(number) if number.contains('.') => InterpolationType::Float,
                Literal::Number(_) => InterpolationType::Integer,
            };
            types.insert(name.to_owned(), value_type);
        });
    }
    types
}

/// What to report about a declaration, when the variable starts as something other than nothing.
pub(super) fn starting_value(declaration: &str) -> Option<String> {
    let Some((name, value)) = parts(declaration) else {
        return Some(format!("`<<declare {declaration}>>` is left out."));
    };
    let shown = match value {
        Literal::Text("") | Literal::Boolean(false) => return None,
        Literal::Text(text) => format!("\"{text}\""),
        Literal::Boolean(value) => value.to_string(),
        Literal::Number(number) if number.parse() == Ok(0.0) => return None,
        Literal::Number(number) => number,
    };
    Some(format!(
        "`${name}` starts as `{shown}` in Yarn Spinner. Your game has to do that now."
    ))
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
