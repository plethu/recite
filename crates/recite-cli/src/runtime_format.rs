use recite_runtime::{ConditionArgument, DialogueArgument};

pub(crate) fn format_condition_query<'a>(
    function: &str,
    arguments: impl IntoIterator<Item = ConditionArgument<'a>>,
) -> String {
    let arguments = arguments
        .into_iter()
        .map(format_runtime_argument)
        .collect::<Vec<_>>()
        .join(", ");
    format!("{function}({arguments})")
}

pub(crate) fn format_effect_arguments(arguments: &[DialogueArgument]) -> String {
    let arguments = arguments
        .iter()
        .map(ConditionArgument::from)
        .map(format_runtime_argument)
        .collect::<Vec<_>>()
        .join(", ");
    format!("({arguments})")
}

// Invariant: serde_json string serialization has no data-dependent failure path.
#[allow(
    clippy::expect_used,
    reason = "serde_json serialization of a borrowed string has no data-dependent failure"
)]
pub(crate) fn format_runtime_argument(argument: ConditionArgument<'_>) -> String {
    match argument {
        ConditionArgument::Identifier(value) => value.to_owned(),
        ConditionArgument::String(value) => {
            serde_json::to_string(value).expect("serializing a string cannot fail")
        }
        ConditionArgument::Integer(value) => value.to_string(),
        ConditionArgument::Float(value) => value.to_string(),
        ConditionArgument::Boolean(value) => value.to_string(),
    }
}
