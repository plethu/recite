use recite_core::{
    ChoiceId, EffectId, LineId,
    ast::{
        Argument, CallArgument, Choice, ChoiceEcho, Effect, InterpolationBinding, Line,
        MatchPattern,
    },
    compiled::{
        CompiledArgument, CompiledChoiceEcho, CompiledConditionCall, CompiledConditionExpression,
        CompiledInterpolationBinding, CompiledMatchPattern,
    },
    schema::{ArgumentPlaces, ParameterDefinition, ProjectSchema},
};

use super::CompileError;

pub(in crate::compile) fn required_line_id(line: &Line) -> Result<LineId, CompileError> {
    line.id.clone().ok_or_else(|| {
        CompileError::InvalidValidatedInput("validated line is missing a line ID".to_owned())
    })
}

pub(in crate::compile) fn required_choice_id(choice: &Choice) -> Result<ChoiceId, CompileError> {
    choice.id.clone().ok_or_else(|| {
        CompileError::InvalidValidatedInput("validated choice is missing a choice ID".to_owned())
    })
}

pub(in crate::compile) fn compile_choice_echo(echo: &ChoiceEcho) -> CompiledChoiceEcho {
    match echo {
        ChoiceEcho::None => CompiledChoiceEcho::None,
        ChoiceEcho::SelectedText => CompiledChoiceEcho::SelectedText,
        ChoiceEcho::Line(line_id) => CompiledChoiceEcho::ExplicitLine(line_id.clone()),
    }
}

pub(in crate::compile) fn compile_interpolation_bindings(
    bindings: &[InterpolationBinding],
) -> Vec<CompiledInterpolationBinding> {
    bindings
        .iter()
        .map(|binding| CompiledInterpolationBinding {
            name: binding.name.clone(),
            value: binding.value.clone(),
            value_type: binding.value_type,
        })
        .collect()
}

pub(in crate::compile) fn compile_match_pattern(pattern: &MatchPattern) -> CompiledMatchPattern {
    match pattern {
        MatchPattern::Variant(value) => CompiledMatchPattern::Variant(value.clone()),
        MatchPattern::Wildcard => CompiledMatchPattern::Wildcard,
    }
}

pub(in crate::compile) fn compile_condition_expression(
    condition: &recite_core::ast::ConditionExpression,
    schema: Option<&ProjectSchema>,
) -> Result<CompiledConditionExpression, CompileError> {
    let group = |expressions: &[recite_core::ast::ConditionExpression]| {
        expressions
            .iter()
            .map(|expression| compile_condition_expression(expression, schema))
            .collect::<Result<Vec<_>, _>>()
    };
    Ok(match condition {
        recite_core::ast::ConditionExpression::Call(call) => {
            CompiledConditionExpression::Call(compile_condition_call(call, schema)?)
        }
        recite_core::ast::ConditionExpression::And(and) => {
            CompiledConditionExpression::And(group(&and.expressions)?)
        }
        recite_core::ast::ConditionExpression::Or(or) => {
            CompiledConditionExpression::Or(group(&or.expressions)?)
        }
        recite_core::ast::ConditionExpression::Not(unary) => CompiledConditionExpression::Not(
            Box::new(compile_condition_expression(&unary.expression, schema)?),
        ),
        recite_core::ast::ConditionExpression::Grouped(unary) => {
            compile_condition_expression(&unary.expression, schema)?
        }
    })
}

pub(in crate::compile) fn compile_condition_call(
    call: &recite_core::ast::ConditionCall,
    schema: Option<&ProjectSchema>,
) -> Result<CompiledConditionCall, CompileError> {
    let params = schema
        .and_then(|schema| schema.conditions.get(&call.function))
        .map(|definition| definition.params.as_slice());
    Ok(CompiledConditionCall {
        function: call.function.clone(),
        args: compile_arguments(&call.function, &call.args, params)?,
    })
}

/// The call's values in schema order. Without a schema they are already in the only order known.
pub(in crate::compile) fn compile_arguments(
    function: &str,
    args: &[CallArgument],
    params: Option<&[ParameterDefinition]>,
) -> Result<Vec<CompiledArgument>, CompileError> {
    if args.iter().all(|argument| argument.name.is_none()) {
        return Ok(args
            .iter()
            .map(|argument| compile_argument(&argument.value))
            .collect());
    }
    ArgumentPlaces::new(params.unwrap_or_default(), args)
        .arguments()
        .iter()
        .map(|index| index.map(|index| compile_argument(&args[index].value)))
        .collect::<Option<Vec<_>>>()
        .filter(|compiled| compiled.len() == args.len())
        .ok_or_else(|| {
            CompileError::InvalidValidatedInput(format!(
                "validated call to `{function}` has misplaced arguments"
            ))
        })
}

fn compile_argument(argument: &Argument) -> CompiledArgument {
    match argument {
        Argument::Identifier(value) => CompiledArgument::Identifier(value.clone()),
        Argument::Value(value) => CompiledArgument::Value(value.clone()),
    }
}

pub(in crate::compile) fn effect_id_for(effect: &Effect) -> Result<EffectId, CompileError> {
    EffectId::new(format!(
        "effect:{}:{}:{}",
        effect.span.file,
        effect.span.start.line(),
        effect.span.start.column()
    ))
    .map_err(|error| CompileError::InvalidValidatedInput(error.to_string()))
}
