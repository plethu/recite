//! What reading a JSON document changed.
use serde_json::{Map, Value};

/// A place where the document isn't as it was.
pub(crate) struct Difference<'a> {
    /// A JSON Pointer into the first document.
    pub(crate) pointer: String,
    pub(crate) change: Change<'a>,
}

pub(crate) enum Change<'a> {
    Lost,
    Added(&'a Value),
    /// Dialogue that differs only in its spaces and line breaks.
    Spacing,
    Other {
        before: &'a Value,
        after: &'a Value,
    },
}

/// Where `after` isn't the same as `before`. A property that says nothing, such as an empty list,
/// can be missing from either.
pub(crate) fn differences<'a>(before: &'a Value, after: &'a Value) -> Vec<Difference<'a>> {
    let mut found = Vec::new();
    compare(before, after, String::new(), false, &mut found);
    found
}

/// Properties whose text is dialogue, a translation or a comment, rather than a name.
const PROSE: [&str; 3] = ["comments", "text", "texts"];

fn compare<'a>(
    before: &'a Value,
    after: &'a Value,
    pointer: String,
    is_prose: bool,
    found: &mut Vec<Difference<'a>>,
) {
    let change = match (before, after) {
        (Value::Object(before), Value::Object(after)) => {
            return compare_properties(before, after, &pointer, is_prose, found);
        }
        (Value::Array(before), Value::Array(after)) if before.len() == after.len() => {
            for (index, (before, after)) in before.iter().zip(after).enumerate() {
                compare(before, after, format!("{pointer}/{index}"), is_prose, found);
            }
            return;
        }
        (Value::Number(before), Value::Number(after))
            if before.as_i64() == after.as_i64() && before.as_f64() == after.as_f64() =>
        {
            return;
        }
        (Value::String(before), Value::String(after))
            if is_prose
                && before != after
                && before.split_whitespace().eq(after.split_whitespace()) =>
        {
            Change::Spacing
        }
        _ if before == after => return,
        _ => Change::Other { before, after },
    };
    found.push(Difference { pointer, change });
}

fn compare_properties<'a>(
    before: &'a Map<String, Value>,
    after: &'a Map<String, Value>,
    pointer: &str,
    is_prose: bool,
    found: &mut Vec<Difference<'a>>,
) {
    let at = |key: &str| format!("{pointer}/{}", key.replace('~', "~0").replace('/', "~1"));
    for (key, value) in before {
        let is_prose = is_prose || PROSE.contains(&key.as_str());
        match (after.get(key), named(key)) {
            (Some(after), Some(name)) => compare_named(value, after, name, &at(key), found),
            (Some(after), None) => compare(value, after, at(key), is_prose, found),
            (None, _) if says_nothing(value) => {}
            (None, _) => found.push(Difference {
                pointer: at(key),
                change: Change::Lost,
            }),
        }
    }
    for (key, value) in after {
        if !before.contains_key(key) && !says_nothing(value) {
            found.push(Difference {
                pointer: at(key),
                change: Change::Added(value),
            });
        }
    }
}

/// The property that tells apart the items of a list whose order means nothing.
fn named(key: &str) -> Option<&'static str> {
    match key {
        "args" => Some("parameter"),
        "placeholders" => Some("name"),
        _ => None,
    }
}

fn compare_named<'a>(
    before: &'a Value,
    after: &'a Value,
    name: &str,
    pointer: &str,
    found: &mut Vec<Difference<'a>>,
) {
    let (Some(items), Some(others)) = (before.as_array(), after.as_array()) else {
        return compare(before, after, pointer.to_owned(), false, found);
    };
    for (index, item) in items.iter().enumerate() {
        let other = match item.get(name) {
            Some(own) => others.iter().find(|other| other.get(name) == Some(own)),
            None => others.get(index),
        };
        let pointer = format!("{pointer}/{index}");
        match other {
            Some(other) => compare(item, other, pointer, false, found),
            None => found.push(Difference {
                pointer,
                change: Change::Lost,
            }),
        }
    }
}

fn says_nothing(value: &Value) -> bool {
    match value {
        Value::Null | Value::Bool(false) => true,
        Value::Array(values) => values.is_empty(),
        Value::Object(properties) => properties.is_empty(),
        Value::Bool(true) | Value::Number(_) | Value::String(_) => false,
    }
}
