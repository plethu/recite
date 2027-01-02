use std::collections::BTreeMap;

use recite_core::{
    ScalarValue,
    compiled::views::{InterpolationBindingView, InterpolationBindings},
};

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
    write_template(template, |name, output| {
        let Some(value) = resolve(name)? else {
            return Ok(false);
        };
        output.push_str(value.as_ref());
        Ok(true)
    })
}

fn write_template(
    template: &str,
    mut write_value: impl FnMut(&str, &mut String) -> Result<bool, DialogueError>,
) -> Result<String, DialogueError> {
    let Some(mut literal_end) = memchr::memchr2(b'\\', b'{', template.as_bytes()) else {
        return Ok(template.to_owned());
    };
    let mut output = String::with_capacity(template.len());
    let mut cursor = 0;
    while cursor < template.len() {
        let remaining = &template[cursor..];
        output.push_str(&remaining[..literal_end]);
        cursor += literal_end;
        let remaining = &remaining[literal_end..];
        if remaining.is_empty() {
            break;
        }
        if let Some(brace @ ('{' | '}')) = recite_core::escaped_literal(remaining) {
            output.push(brace);
            cursor += 2;
        } else if remaining.starts_with('{') {
            let Some(close) = remaining.find('}') else {
                return Err(DialogueError::InvalidInterpolationSyntax {
                    reason: "unterminated placeholder".to_owned(),
                });
            };
            let name = &remaining[1..close];
            if !write_value(name, &mut output)? {
                return Err(DialogueError::InvalidInterpolationSyntax {
                    reason: format!("placeholder `{name}` has no renderable value"),
                });
            }
            cursor += close + 1;
        } else {
            output.push('\\');
            cursor += 1;
        }
        let remaining = &template[cursor..];
        literal_end = memchr::memchr2(b'\\', b'{', remaining.as_bytes()).unwrap_or(remaining.len());
    }
    Ok(output)
}

pub(in crate::traversal) fn render_bound_template(
    template: &str,
    bindings: InterpolationBindings<'_>,
    values: Option<&dyn InterpolationValueProvider>,
) -> Result<String, DialogueError> {
    if bindings.is_empty() {
        return render_template(template, |_| Ok(None::<&str>));
    }
    let mut bindings = bindings.iter();
    let Some(first) = bindings.next().transpose()? else {
        return render_template(template, |_| Ok(None::<&str>));
    };
    let text = bound_text(first, values, None)?;
    if bindings.len() == 0 {
        return render_template(template, |name| {
            Ok((name == first.name).then_some(text.as_str()))
        });
    }
    let mut resolved = BTreeMap::from([(first.name, text)]);
    for binding in bindings {
        let binding = binding?;
        resolved.insert(binding.name, bound_text(binding, values, None)?);
    }
    render_template(template, |name| Ok(resolved.get(name).map(String::as_str)))
}

/// Renders a plural arm, looking up only the values it names: a singular arm may leave out the
/// count or another placeholder.
pub(super) fn render_selected_bound_template(
    template: &str,
    bindings: InterpolationBindings<'_>,
    values: Option<&dyn InterpolationValueProvider>,
    resolved_count: Option<ResolvedCount<'_>>,
) -> Result<String, DialogueError> {
    let mut resolved: Vec<(&str, String)> = Vec::new();
    write_template(template, |name, output| {
        if let Some((_, text)) = resolved.iter().find(|(seen, _)| *seen == name) {
            output.push_str(text);
        } else {
            let Some(binding) = find_binding(bindings, name)? else {
                return Ok(false);
            };
            let text = bound_text(binding, values, resolved_count)?;
            output.push_str(&text);
            resolved.push((binding.name, text));
        }
        Ok(true)
    })
}

fn bound_text(
    binding: InterpolationBindingView<'_>,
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
            name: binding.value.to_owned(),
        });
    };
    let value = values
        .lookup_value(binding.value)
        .map_err(|error| DialogueError::InterpolationValueFailed {
            name: binding.value.to_owned(),
            reason: error.reason().to_owned(),
        })?
        .ok_or_else(|| DialogueError::MissingInterpolationValue {
            name: binding.value.to_owned(),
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

pub(super) fn find_binding<'a>(
    bindings: InterpolationBindings<'a>,
    name: &str,
) -> Result<Option<InterpolationBindingView<'a>>, DialogueError> {
    for binding in bindings.iter() {
        let binding = binding?;
        if binding.name == name {
            return Ok(Some(binding));
        }
    }
    Ok(None)
}
