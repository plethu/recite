use recite_runtime::{ConditionArgument, DialogueArgument};

use crate::runtime_format::{
    format_condition_query, format_effect_arguments as format_effect_args,
};

use super::model::TraceScalar;

pub(in crate::runtime_fixture) fn condition_query_text(
    function: &str,
    arguments: &[TraceScalar],
) -> String {
    format_condition_query(
        function,
        arguments.iter().map(trace_scalar_display_argument),
    )
}

fn trace_scalar_display_argument(argument: &TraceScalar) -> ConditionArgument<'_> {
    match argument {
        TraceScalar::Identifier(value) => ConditionArgument::Identifier(value),
        TraceScalar::String(value) => ConditionArgument::String(value),
        TraceScalar::Integer(value) => ConditionArgument::Integer(*value),
        TraceScalar::Float(value) => ConditionArgument::Float(*value),
        TraceScalar::Boolean(value) => ConditionArgument::Boolean(*value),
    }
}

pub(in crate::runtime_fixture) fn format_effect_arguments(
    arguments: &[DialogueArgument],
) -> String {
    format_effect_args(arguments)
}
