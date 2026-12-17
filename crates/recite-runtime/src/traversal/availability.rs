use recite_core::compiled::{
    CompiledArgument, CompiledAvailabilityReasonArgValue, CompiledConditionCall,
    CompiledConditionExpression,
};

use crate::DialogueError;
use crate::context::{ConditionExpectedType, ConditionQuery, ConditionValue, DialogueContext};
use crate::event::{
    ChoiceAvailability, ChoiceAvailabilityReason, ChoiceAvailabilityReasonArg,
    ChoiceAvailabilityReasonOrigin, ChoiceAvailabilityReasonTree, DialogueArgument,
};
use crate::locale::TextDomain;

use super::asset::AssetView;
use super::malformed;
use super::output::LocaleLookup;

#[derive(Clone, Copy)]
enum AvailabilityGroup {
    All,
    Any,
}

pub(super) fn choice_availability(
    asset: AssetView<'_>,
    requirement: Option<&CompiledConditionExpression>,
    requirement_source_text: Option<&str>,
    primary_reason_override: Option<&recite_core::AvailabilityReasonId>,
    context: &dyn DialogueContext,
    locale: LocaleLookup<'_>,
) -> Result<ChoiceAvailability, DialogueError> {
    let Some(requirement) = requirement else {
        return Ok(ChoiceAvailability::Available);
    };

    let (is_available, reason_tree) = evaluate_availability_expression(
        asset,
        context,
        requirement,
        requirement_source_text,
        0,
        locale,
    )?;
    if is_available {
        return Ok(ChoiceAvailability::Available);
    }

    let primary_reason = match primary_reason_override {
        Some(reason) => reason_for_id(
            asset,
            reason,
            locale,
            requirement_source_text.map(|source_text| {
                ChoiceAvailabilityReasonOrigin::RequirementExpression {
                    source_text: source_text.to_owned(),
                }
            }),
        )?,
        None => None,
    };

    Ok(ChoiceAvailability::unavailable(primary_reason, reason_tree))
}

fn evaluate_availability_expression(
    asset: AssetView<'_>,
    context: &dyn DialogueContext,
    expression: &CompiledConditionExpression,
    requirement_source_text: Option<&str>,
    depth: usize,
    locale: LocaleLookup<'_>,
) -> Result<(bool, Option<ChoiceAvailabilityReasonTree>), DialogueError> {
    if depth > recite_core::compiled::MAX_COMPILED_CONDITION_DEPTH {
        return Err(DialogueError::ConditionDepthLimitExceeded {
            limit: recite_core::compiled::MAX_COMPILED_CONDITION_DEPTH,
        });
    }

    match expression {
        CompiledConditionExpression::Call(call) => {
            evaluate_availability_call(asset, context, call, requirement_source_text, locale)
        }
        CompiledConditionExpression::And(expressions) => evaluate_availability_group(
            asset,
            context,
            expressions,
            requirement_source_text,
            depth,
            locale,
            AvailabilityGroup::All,
        ),
        CompiledConditionExpression::Or(expressions) => evaluate_availability_group(
            asset,
            context,
            expressions,
            requirement_source_text,
            depth,
            locale,
            AvailabilityGroup::Any,
        ),
        CompiledConditionExpression::Not(expression) => {
            let (child_available, _) = evaluate_availability_expression(
                asset,
                context,
                expression,
                requirement_source_text,
                depth + 1,
                locale,
            )?;
            Ok((!child_available, None))
        }
    }
}

fn evaluate_availability_group(
    asset: AssetView<'_>,
    context: &dyn DialogueContext,
    expressions: &[CompiledConditionExpression],
    requirement_source_text: Option<&str>,
    depth: usize,
    locale: LocaleLookup<'_>,
    group: AvailabilityGroup,
) -> Result<(bool, Option<ChoiceAvailabilityReasonTree>), DialogueError> {
    if expressions.is_empty() {
        let operator = match group {
            AvailabilityGroup::All => "and",
            AvailabilityGroup::Any => "or",
        };
        return Err(malformed(format!(
            "condition `{operator}` expression has no children"
        )));
    }

    let mut failed_children = Vec::new();
    let mut any_failed = false;
    for expression in expressions {
        let (is_available, child_tree) = evaluate_availability_expression(
            asset,
            context,
            expression,
            requirement_source_text,
            depth + 1,
            locale,
        )?;
        if !is_available {
            any_failed = true;
            if let Some(child_tree) = child_tree {
                failed_children.push(child_tree);
            }
        } else if matches!(group, AvailabilityGroup::Any) {
            return Ok((true, None));
        }
    }

    let is_available = !any_failed;
    let reason_tree = (!is_available && !failed_children.is_empty()).then_some(match group {
        AvailabilityGroup::All => ChoiceAvailabilityReasonTree::All(failed_children),
        AvailabilityGroup::Any => ChoiceAvailabilityReasonTree::Any(failed_children),
    });
    Ok((is_available, reason_tree))
}

fn evaluate_availability_call(
    asset: AssetView<'_>,
    context: &dyn DialogueContext,
    call: &CompiledConditionCall,
    requirement_source_text: Option<&str>,
    locale: LocaleLookup<'_>,
) -> Result<(bool, Option<ChoiceAvailabilityReasonTree>), DialogueError> {
    let is_available = match context
        .evaluate_condition(ConditionQuery::boolean(&call.function, &call.args))
        .map_err(|error| DialogueError::ConditionEvaluationFailed {
            function: call.function.clone(),
            reason: error.reason().to_owned(),
            kind: error.kind(),
        })? {
        ConditionValue::Bool(value) => value,
        value => {
            return Err(DialogueError::ConditionResultTypeMismatch {
                function: call.function.clone(),
                expected: ConditionExpectedType::Bool,
                actual: value.kind(),
            });
        }
    };

    if is_available {
        return Ok((true, None));
    }

    let reason = reason_for_call(asset, call, locale)?
        .map(ChoiceAvailabilityReasonTree::Reason)
        .or_else(|| {
            requirement_source_text
                .map(str::to_owned)
                .map(ChoiceAvailabilityReasonTree::RequirementSourceText)
        });

    Ok((false, reason))
}

fn reason_for_call(
    asset: AssetView<'_>,
    call: &CompiledConditionCall,
    locale: LocaleLookup<'_>,
) -> Result<Option<ChoiceAvailabilityReason>, DialogueError> {
    let Some(mapping) = asset.condition_availability_reason(&call.function) else {
        return Ok(None);
    };
    let args = mapping
        .args
        .iter()
        .map(|binding| {
            Ok(ChoiceAvailabilityReasonArg {
                name: binding.name.clone(),
                value: reason_arg_value(&binding.value, call)?,
            })
        })
        .collect::<Result<Vec<_>, DialogueError>>()?;
    reason_for_id_with_args(
        asset,
        &mapping.reason,
        locale,
        Some(ChoiceAvailabilityReasonOrigin::ConditionCall {
            function: call.function.clone(),
            args: call.args.iter().map(Into::into).collect(),
        }),
        args,
    )
}

fn reason_for_id(
    asset: AssetView<'_>,
    reason_id: &recite_core::AvailabilityReasonId,
    locale: LocaleLookup<'_>,
    origin: Option<ChoiceAvailabilityReasonOrigin>,
) -> Result<Option<ChoiceAvailabilityReason>, DialogueError> {
    reason_for_id_with_args(asset, reason_id, locale, origin, std::iter::empty())
}

fn reason_for_id_with_args(
    asset: AssetView<'_>,
    reason_id: &recite_core::AvailabilityReasonId,
    locale: LocaleLookup<'_>,
    origin: Option<ChoiceAvailabilityReasonOrigin>,
    args: impl IntoIterator<Item = ChoiceAvailabilityReasonArg>,
) -> Result<Option<ChoiceAvailabilityReason>, DialogueError> {
    let Some(reason) = asset.availability_reason(reason_id) else {
        return Err(malformed(format!(
            "availability reason `{reason_id}` is not in compiled availability reason table"
        )));
    };
    let args = args.into_iter().collect::<Vec<_>>();
    let authored_source_text = reason.template.clone();
    // ast-grep-ignore: traversal-core-helpers — the event hands this copy to the host; decoding adds one scan
    let source_text = recite_core::decode_interpolation_text(&authored_source_text);
    let localized_template =
        localise_reason_template(reason.id.as_str(), &authored_source_text, locale)?;
    let text = super::interpolation::render_template(&localized_template, |name| {
        Ok(args
            .iter()
            .find(|arg| arg.name == name)
            .map(|arg| availability_value_text(&arg.value)))
    })?;
    Ok(Some(ChoiceAvailabilityReason {
        id: reason.id.clone(),
        source_text,
        text,
        origin,
        args,
    }))
}

fn reason_arg_value(
    value: &CompiledAvailabilityReasonArgValue,
    call: &CompiledConditionCall,
) -> Result<DialogueArgument, DialogueError> {
    match value {
        CompiledAvailabilityReasonArgValue::ConditionArg(index) => {
            condition_argument_value(*index, &call.args)
        }
        CompiledAvailabilityReasonArgValue::Literal(value) => Ok(value.into()),
    }
}

fn condition_argument_value(
    index: u32,
    args: &[CompiledArgument],
) -> Result<DialogueArgument, DialogueError> {
    args.get(index as usize).map(Into::into).ok_or_else(|| {
        malformed(format!(
            "availability reason condition argument index {index} is out of range"
        ))
    })
}

fn localise_reason_template(
    id: &str,
    source_text: &str,
    locale: LocaleLookup<'_>,
) -> Result<String, DialogueError> {
    let text = if let Some((locale_id, provider)) = locale.locale.zip(locale.provider) {
        let resolved = provider
            .lookup_with_provenance(
                id,
                source_text,
                TextDomain::AvailabilityReason,
                locale_id,
                locale.variant,
            )
            .map_err(|error| DialogueError::LocaleLookupFailed {
                id: id.to_owned(),
                reason: error.reason().to_owned(),
            })?;
        if let Some(trace) = locale.trace {
            trace.record_localized_lookup(
                id,
                source_text,
                TextDomain::AvailabilityReason,
                &resolved,
            );
        }
        match resolved.into_template() {
            Some(translation) => {
                // ast-grep-ignore: traversal-core-helpers — a translation arrives at runtime
                recite_core::validate_translation_placeholders(source_text, &translation).map_err(
                    |error| DialogueError::InvalidInterpolationSyntax {
                        reason: error.message(),
                    },
                )?;
                translation
            }
            None => source_text.to_owned(),
        }
    } else {
        source_text.to_owned()
    };
    if let Some(trace) = locale.trace {
        trace.record_localized_availability_template(id, &text);
    }
    Ok(text)
}

fn availability_value_text(value: &DialogueArgument) -> String {
    match value {
        DialogueArgument::Identifier(value) | DialogueArgument::String(value) => value.clone(),
        DialogueArgument::Integer(value) => value.to_string(),
        DialogueArgument::Float(value) => value.to_string(),
        DialogueArgument::Boolean(value) => value.to_string(),
    }
}
