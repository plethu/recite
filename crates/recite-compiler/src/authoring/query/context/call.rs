//! Finding the call a cursor is writing an argument of.

use recite_core::lexical::is_symbol_continue;

/// The call a cursor is in, seen from the argument it is writing.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(in crate::authoring::query) struct OpenCall {
    pub(in crate::authoring::query) function: String,
    /// How many arguments before this one have no name.
    pub(in crate::authoring::query) by_position: usize,
    /// The names of the other arguments.
    pub(in crate::authoring::query) named: Vec<String>,
    /// Whether this argument's name already has its `=`, after the cursor.
    pub(in crate::authoring::query) assigned: bool,
}

/// What a cursor inside a call is writing.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) enum OpenArgument {
    /// The start of an argument, where a name can go.
    Name(OpenCall),
    /// A value that a name can't replace.
    Value,
}

/// The argument being written between `before` and `after` in the innermost open call.
/// Parentheses that only group a condition open no call.
pub(super) fn open_argument(before: &str, after: &str) -> Option<OpenArgument> {
    let mut open = Vec::new();
    for (index, character) in syntax(before) {
        match character {
            '(' => open.push(index),
            ')' => {
                open.pop();
            }
            _ => {}
        }
    }
    let start = open.pop()?;
    let function = before[..start]
        .trim_end()
        .rsplit(|character| !is_symbol_continue(character))
        .next()
        .filter(|function| !matches!(*function, "" | "and" | "or" | "not"))?;
    let mut previous = split_arguments(&before[start + 1..]);
    let current = previous.pop()?;
    if current.contains(['"', '=']) {
        return Some(OpenArgument::Value);
    }
    let end = syntax(after)
        .find(|(_, character)| *character == ')')
        .map_or(after.len(), |(index, _)| index);
    let following = split_arguments(&after[..end]);
    let assigned = following.first().is_some_and(|rest| {
        rest.trim_start_matches(is_symbol_continue)
            .trim_start()
            .starts_with('=')
    });
    let by_position = previous
        .iter()
        .filter(|argument| argument_name(argument).is_none())
        .count();
    let named = previous
        .iter()
        .chain(following.iter().skip(1))
        .filter_map(|argument| argument_name(argument))
        .map(ToOwned::to_owned)
        .collect();
    Some(OpenArgument::Name(OpenCall {
        function: function.to_owned(),
        by_position,
        named,
        assigned,
    }))
}

fn argument_name(argument: &str) -> Option<&str> {
    let (name, _) = argument.split_once('=')?;
    (!name.contains('"')).then(|| name.trim())
}

fn split_arguments(text: &str) -> Vec<&str> {
    let mut start = 0;
    let mut arguments = Vec::new();
    for (index, _) in syntax(text).filter(|(_, character)| *character == ',') {
        arguments.push(&text[start..index]);
        start = index + 1;
    }
    arguments.push(&text[start..]);
    arguments
}

/// The characters of `text` outside quoted strings.
fn syntax(text: &str) -> impl Iterator<Item = (usize, char)> {
    let mut quoted = false;
    let mut escaped = false;
    text.char_indices().filter(move |(_, character)| {
        if escaped {
            escaped = false;
            return false;
        }
        match character {
            '\\' => escaped = quoted,
            '"' => quoted.toggle(),
            _ => return !quoted,
        }
        false
    })
}

#[cfg(test)]
mod tests;
