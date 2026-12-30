use std::{fmt::Write as _, ops::Range};

use recite_core::ast::ConditionExpression;

use super::{RuleExpression, span_range};
use crate::EditError;

type Patch = (Range<usize>, String);

/// Retain the source for the parts of the requirement the writer kept.
pub(super) fn condition_edits(
    source: &str,
    parsed: &ConditionExpression,
    original: &RuleExpression,
    draft: &RuleExpression,
) -> Result<Option<Vec<Patch>>, EditError> {
    let mut patches = Vec::new();
    if let RuleExpression::All(items) = draft
        && let Some((first, added)) = items.split_first()
        && first == original
        && !added.is_empty()
    {
        let range = span_range(source, parsed.span())?;
        let mut suffix = append_operands(added, " and ")?;
        suffix.push(')');
        return Ok(Some(vec![
            (range.start..range.start, "(".to_owned()),
            (range.end..range.end, suffix),
        ]));
    }
    let preserved = collect(source, parsed, original, draft, &mut patches)?;
    Ok(preserved.then_some(patches))
}

fn collect(
    source: &str,
    parsed: &ConditionExpression,
    original: &RuleExpression,
    draft: &RuleExpression,
    patches: &mut Vec<Patch>,
) -> Result<bool, EditError> {
    if original == draft {
        return Ok(true);
    }
    match (parsed, original, draft) {
        (
            ConditionExpression::Call(call),
            RuleExpression::Call {
                function,
                arguments,
            },
            RuleExpression::Call {
                function: edited,
                arguments: values,
            },
        ) if function == edited && arguments.len() == values.len() => {
            for ((argument, value), parsed_arg) in arguments.iter().zip(values).zip(&call.args) {
                if argument == value {
                    continue;
                }
                if !value.differs_only_in_value(argument) {
                    return Ok(false);
                }
                let span = parsed_arg.value_span.as_ref().ok_or(EditError::Position)?;
                patches.push((span_range(source, span)?, value.source()?));
            }
        }
        (
            ConditionExpression::And(group),
            RuleExpression::All(before),
            RuleExpression::All(after),
        )
        | (
            ConditionExpression::Or(group),
            RuleExpression::Any(before),
            RuleExpression::Any(after),
        ) => {
            if after.len() < before.len() {
                return remove_operands(source, &group.expressions, before, after, patches);
            }
            for ((before, after), parsed) in before.iter().zip(after).zip(&group.expressions) {
                edit_child(source, parsed, before, after, patches)?;
            }
            if let Some(added) = after.get(before.len()..).filter(|items| !items.is_empty()) {
                let separator = if matches!(original, RuleExpression::All(_)) {
                    " and "
                } else {
                    " or "
                };
                let end = span_range(source, parsed.span())?.end;
                patches.push((end..end, append_operands(added, separator)?));
            }
        }
        (
            ConditionExpression::Not(unary),
            RuleExpression::Not(before),
            RuleExpression::Not(after),
        )
        | (
            ConditionExpression::Grouped(unary),
            RuleExpression::Group(before),
            RuleExpression::Group(after),
        ) => {
            edit_child(source, &unary.expression, before, after, patches)?;
        }
        _ => return Ok(false),
    }
    Ok(true)
}

fn edit_child(
    source: &str,
    parsed: &ConditionExpression,
    before: &RuleExpression,
    after: &RuleExpression,
    patches: &mut Vec<Patch>,
) -> Result<(), EditError> {
    let start = patches.len();
    if !collect(source, parsed, before, after, patches)? {
        patches.truncate(start);
        patches.push((span_range(source, parsed.span())?, after.source()?));
    }
    Ok(())
}

fn append_operands(items: &[RuleExpression], separator: &str) -> Result<String, EditError> {
    let mut text = String::new();
    for item in items {
        let _ = write!(text, "{separator}{}", item.source()?);
    }
    Ok(text)
}

fn remove_operands(
    source: &str,
    parsed: &[ConditionExpression],
    before: &[RuleExpression],
    after: &[RuleExpression],
    patches: &mut Vec<Patch>,
) -> Result<bool, EditError> {
    if after.is_empty() {
        return Ok(false);
    }
    let mut remaining = before.iter().zip(parsed);
    let start = span_range(source, parsed[0].span())?.start;
    let mut previous_end = None;
    for kept in after {
        let mut last_removed = None;
        let Some((original, retained)) = remaining.find(|(candidate, expression)| {
            if *candidate == kept || matches!((*candidate, kept),
                (RuleExpression::Call { function: a, .. }, RuleExpression::Call { function: b, .. }) if a == b) {
                true
            } else {
                last_removed = Some(*expression);
                false
            }
        }) else {
            return Ok(false);
        };
        edit_child(source, retained, original, kept, patches)?;
        let retained = span_range(source, retained.span())?;
        if let Some(removed) = last_removed {
            let deleted = match previous_end {
                None => start..retained.start,
                Some(end) => end..span_range(source, removed.span())?.end,
            };
            patches.push((deleted, String::new()));
        }
        previous_end = Some(retained.end);
    }
    if let Some((_, last)) = remaining.next_back() {
        let end = previous_end.ok_or(EditError::Position)?;
        patches.push((end..span_range(source, last.span())?.end, String::new()));
    }
    Ok(true)
}
