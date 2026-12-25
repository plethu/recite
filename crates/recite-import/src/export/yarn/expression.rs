//! Arguments as Yarn Spinner has them.
use recite_core::ScalarValue;
use recite_core::ast::Argument;

/// An argument inside an expression.
pub(super) fn value(argument: &Argument) -> String {
    match argument {
        Argument::Identifier(text) | Argument::Value(ScalarValue::String(text)) => quoted(text),
        Argument::Value(ScalarValue::Integer(number)) => number.to_string(),
        Argument::Value(ScalarValue::Float(number)) => number.to_string(),
        Argument::Value(ScalarValue::Boolean(value)) => value.to_string(),
    }
}

/// What Yarn can't carry from an argument inside an expression.
pub(super) fn value_losses(argument: &Argument) -> Vec<&'static str> {
    match argument {
        Argument::Identifier(text) | Argument::Value(ScalarValue::String(text)) => {
            quoted_losses(text)
        }
        Argument::Value(ScalarValue::Integer(number)) if !is_exact(*number) => {
            vec!["Yarn Spinner rounds this number. It keeps about seven digits."]
        }
        Argument::Value(
            ScalarValue::Integer(_) | ScalarValue::Float(_) | ScalarValue::Boolean(_),
        ) => Vec::new(),
    }
}

/// Yarn's numbers are 32-bit floats, which hold every whole number up to here.
fn is_exact(number: i64) -> bool {
    number.unsigned_abs() <= 1 << f32::MANTISSA_DIGITS
}

/// `text` as a string in an expression. Yarn passes the game what's between the quotes as it's
/// written, so nothing can be escaped.
pub(super) fn quoted(text: &str) -> String {
    let mut quoted = String::from("\"");
    for character in text.chars() {
        match character {
            '"' => quoted.push('\''),
            '\\' => quoted.push_str(r"\\"),
            '\n' | '\r' => quoted.push(' '),
            _ => quoted.push(character),
        }
    }
    quoted.push('"');
    quoted
}

pub(super) fn quoted_losses(text: &str) -> Vec<&'static str> {
    let mut losses = Vec::new();
    if text.contains('"') {
        losses
            .push("`\"` became `'`. Yarn Spinner can't have `\"` in the text it gives a function.");
    }
    if text.contains('\\') {
        losses.push(r"`\` became `\\` in the text the function gets from Yarn Spinner.");
    }
    losses.extend(line_break_loss(text));
    losses
}

/// An argument inside a command. The game splits it at spaces, outside quotes, and reads `\"` and
/// `\\` inside them.
pub(super) fn command_word(argument: &Argument) -> String {
    let text = match argument {
        Argument::Identifier(text) | Argument::Value(ScalarValue::String(text)) => text,
        Argument::Value(
            ScalarValue::Integer(_) | ScalarValue::Float(_) | ScalarValue::Boolean(_),
        ) => {
            return value(argument);
        }
    };
    let is_word = !text.is_empty()
        && !text.contains(|character: char| {
            character.is_whitespace() || matches!(character, '"' | '\\' | '{' | '}' | '>')
        });
    if is_word {
        return text.clone();
    }
    let mut word = String::from("\"");
    for character in text.chars() {
        match character {
            '"' => word.push_str(r#"\""#),
            '\\' => word.push_str(r"\\"),
            // Neither can be written in a command, but an expression in one can hold them.
            '{' => word.push_str(r#"{"{"}"#),
            '>' => word.push_str(r#"{">"}"#),
            '\n' | '\r' => word.push(' '),
            _ => word.push(character),
        }
    }
    word.push('"');
    word
}

pub(super) fn command_loss(argument: &Argument) -> Option<&'static str> {
    match argument {
        Argument::Identifier(text) | Argument::Value(ScalarValue::String(text)) => {
            line_break_loss(text)
        }
        Argument::Value(
            ScalarValue::Integer(_) | ScalarValue::Float(_) | ScalarValue::Boolean(_),
        ) => None,
    }
}

fn line_break_loss(text: &str) -> Option<&'static str> {
    text.contains(['\n', '\r'])
        .then_some("A line break becomes a space. Yarn Spinner can't have one here.")
}
