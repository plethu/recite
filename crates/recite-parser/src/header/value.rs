use recite_core::ast::{SourceMetadataScalar, SourceMetadataValue};
use recite_core::lexical::{NameProblem, check_name};

#[derive(Debug, Eq, PartialEq)]
pub(crate) enum ValueError<'a> {
    Malformed,
    Name { name: &'a str, problem: NameProblem },
}

pub(crate) fn parse_value(value: &str) -> Result<SourceMetadataValue, ValueError<'_>> {
    if value.starts_with('[') {
        return parse_array(value).map(SourceMetadataValue::Array);
    }

    parse_scalar(value).map(SourceMetadataValue::Scalar)
}

fn parse_array(value: &str) -> Result<Vec<SourceMetadataScalar>, ValueError<'_>> {
    let inner = value
        .strip_prefix('[')
        .and_then(|value| value.strip_suffix(']'))
        .ok_or(ValueError::Malformed)?;
    let trimmed = inner.trim();

    if trimmed.is_empty() {
        return Ok(Vec::new());
    }

    split_array_items(trimmed)?
        .into_iter()
        .map(|item| parse_scalar(item.trim()))
        .collect()
}

fn split_array_items(value: &str) -> Result<Vec<&str>, ValueError<'_>> {
    let mut items = Vec::new();
    let mut quote = None;
    let mut start = 0;
    let mut cursor = 0;

    while let Some(character) = value[cursor..].chars().next() {
        match character {
            '\\' if quote.is_some() => {
                cursor += character.len_utf8();
                if let Some(escaped) = value[cursor..].chars().next() {
                    cursor += escaped.len_utf8();
                }
            }
            '"' if quote == Some('"') => {
                quote = None;
                cursor += character.len_utf8();
            }
            '"' if quote.is_none() => {
                quote = Some('"');
                cursor += character.len_utf8();
            }
            ',' if quote.is_none() => {
                let item = value[start..cursor].trim();
                if item.is_empty() {
                    return Err(ValueError::Malformed);
                }
                items.push(item);
                cursor += character.len_utf8();
                start = cursor;
            }
            _ => cursor += character.len_utf8(),
        }
    }

    if quote.is_some() {
        return Err(ValueError::Malformed);
    }

    let item = value[start..].trim();
    if item.is_empty() {
        return Err(ValueError::Malformed);
    }
    items.push(item);
    Ok(items)
}

fn parse_scalar(value: &str) -> Result<SourceMetadataScalar, ValueError<'_>> {
    if value == "true" {
        return Ok(SourceMetadataScalar::Bool(true));
    }

    if value == "false" {
        return Ok(SourceMetadataScalar::Bool(false));
    }

    if value.starts_with('"') {
        return unquote(value).map(SourceMetadataScalar::StringLiteral);
    }

    if value.starts_with('[') || value.ends_with(']') || value.contains('"') {
        return Err(ValueError::Malformed);
    }

    if let Ok(integer) = value.parse::<i64>() {
        return Ok(SourceMetadataScalar::Integer(integer));
    }

    if let Ok(float) = value.parse::<f64>() {
        return Ok(SourceMetadataScalar::Float(float));
    }

    match check_name(value) {
        Ok(()) => Ok(SourceMetadataScalar::Symbol(value.to_owned())),
        Err(NameProblem::Character { character, .. }) if character.is_ascii() => {
            Err(ValueError::Malformed)
        }
        Err(problem) => Err(ValueError::Name {
            name: value,
            problem,
        }),
    }
}

fn unquote(value: &str) -> Result<String, ValueError<'_>> {
    let inner = value
        .strip_prefix('"')
        .and_then(|value| value.strip_suffix('"'))
        .ok_or(ValueError::Malformed)?;
    let mut output = String::new();
    let mut chars = inner.chars();

    while let Some(character) = chars.next() {
        if character != '\\' {
            output.push(character);
            continue;
        }

        let Some(escaped) = chars.next() else {
            return Err(ValueError::Malformed);
        };
        match escaped {
            '"' => output.push('"'),
            '\\' => output.push('\\'),
            'n' => output.push('\n'),
            't' => output.push('\t'),
            other => output.push(other),
        }
    }

    Ok(output)
}
