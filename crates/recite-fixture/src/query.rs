use recite_runtime::ConditionArgument;
use recite_runtime::preview::PreviewConditionRequest;

/// A condition query as a fixture's `[conditions]` table keys it: `function(arg, ...)`.
#[must_use]
pub fn condition_query(request: &PreviewConditionRequest) -> String {
    format_condition_query(
        request.query().function(),
        request
            .query()
            .arguments()
            .iter()
            .map(ConditionArgument::from),
    )
}

pub fn format_condition_query<'a>(
    function: &str,
    arguments: impl IntoIterator<Item = ConditionArgument<'a>>,
) -> String {
    let arguments = arguments
        .into_iter()
        .map(format_argument)
        .collect::<Vec<_>>()
        .join(", ");
    format!("{function}({arguments})")
}

/// One argument as written in a query key; strings are quoted and escaped as JSON strings.
// Invariant: serde_json string serialization has no data-dependent failure path.
#[allow(
    clippy::expect_used,
    reason = "serde_json serialization of a borrowed string has no data-dependent failure"
)]
#[must_use]
pub fn format_argument(argument: ConditionArgument<'_>) -> String {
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
