use std::collections::BTreeMap;

use recite_core::{ScalarValue, compiled::CompiledInterpolationBinding};

use crate::DialogueError;
use crate::locale::InterpolationValueProvider;

#[derive(Clone, Copy)]
pub(super) struct ResolvedCount<'a> {
    pub(super) binding_name: &'a str,
    pub(super) value_name: &'a str,
    pub(super) value: i64,
}

/// Render a template with one scanner shared by ordinary text and reason text.
/// Escaped braces are consumed here, and resolver values are never rescanned.
pub(in crate::traversal) fn render_template<T: AsRef<str>>(
    template: &str,
    mut resolve: impl FnMut(&str) -> Result<Option<T>, DialogueError>,
) -> Result<String, DialogueError> {
    let mut output = String::with_capacity(template.len());
    let mut cursor = 0;
    while cursor < template.len() {
        let remaining = &template[cursor..];
        let literal_end =
            memchr::memchr2(b'\\', b'{', remaining.as_bytes()).unwrap_or(remaining.len());
        output.push_str(&remaining[..literal_end]);
        cursor += literal_end;
        let remaining = &remaining[literal_end..];
        if remaining.is_empty() {
            break;
        }
        if remaining.starts_with('\\') {
            let next = remaining.get(1..).and_then(|tail| tail.chars().next());
            if let Some(next @ ('{' | '}')) = next {
                output.push(next);
                cursor += 1 + next.len_utf8();
                continue;
            }
        }
        if remaining.starts_with('{') {
            let Some(close) = remaining.find('}') else {
                return Err(DialogueError::InvalidInterpolationSyntax {
                    reason: "unterminated placeholder".to_owned(),
                });
            };
            let name = &remaining[1..close];
            let Some(value) = resolve(name)? else {
                return Err(DialogueError::InvalidInterpolationSyntax {
                    reason: format!("placeholder `{name}` has no renderable value"),
                });
            };
            output.push_str(value.as_ref());
            cursor += close + 1;
            continue;
        }
        output.push('\\');
        cursor += 1;
    }
    Ok(output)
}

pub(in crate::traversal) fn render_bound_template(
    template: &str,
    bindings: &[CompiledInterpolationBinding],
    values: Option<&dyn InterpolationValueProvider>,
) -> Result<String, DialogueError> {
    let mut resolved = BTreeMap::new();
    for binding in bindings {
        resolved.insert(binding.name.as_str(), bound_text(binding, values, None)?);
    }
    render_template(template, |name| Ok(resolved.get(name).map(String::as_str)))
}

/// Renders a plural arm, looking up only the values it names: a singular arm may leave out the
/// count or another placeholder.
pub(super) fn render_selected_bound_template(
    template: &str,
    bindings: &[CompiledInterpolationBinding],
    values: Option<&dyn InterpolationValueProvider>,
    resolved_count: Option<ResolvedCount<'_>>,
) -> Result<String, DialogueError> {
    let mut resolved: Vec<(&str, String)> = Vec::new();
    render_template(template, |name| {
        if let Some((_, text)) = resolved.iter().find(|(seen, _)| *seen == name) {
            return Ok(Some(text.clone()));
        }
        let Some(binding) = bindings.iter().find(|binding| binding.name == name) else {
            return Ok(None);
        };
        let text = bound_text(binding, values, resolved_count)?;
        resolved.push((binding.name.as_str(), text.clone()));
        Ok(Some(text))
    })
}

fn bound_text(
    binding: &CompiledInterpolationBinding,
    values: Option<&dyn InterpolationValueProvider>,
    resolved_count: Option<ResolvedCount<'_>>,
) -> Result<String, DialogueError> {
    if let Some(resolved_count) = resolved_count.filter(|resolved| {
        resolved.binding_name == binding.name && resolved.value_name == binding.value
    }) {
        return Ok(scalar_text(ScalarValue::Integer(resolved_count.value)));
    }
    let Some(values) = values else {
        return Err(DialogueError::MissingInterpolationValue {
            name: binding.value.clone(),
        });
    };
    let value = values
        .lookup_value(&binding.value)
        .map_err(|error| DialogueError::InterpolationValueFailed {
            name: binding.value.clone(),
            reason: error.reason().to_owned(),
        })?
        .ok_or_else(|| DialogueError::MissingInterpolationValue {
            name: binding.value.clone(),
        })?;
    Ok(scalar_text(value))
}

pub(super) fn value_kind(value: &ScalarValue) -> &'static str {
    match value {
        ScalarValue::String(_) => "string",
        ScalarValue::Integer(_) => "int",
        ScalarValue::Float(_) => "float",
        ScalarValue::Boolean(_) => "bool",
    }
}

fn scalar_text(value: ScalarValue) -> String {
    match value {
        ScalarValue::String(value) => value,
        ScalarValue::Integer(value) => value.to_string(),
        ScalarValue::Float(value) => value.to_string(),
        ScalarValue::Boolean(value) => value.to_string(),
    }
}
