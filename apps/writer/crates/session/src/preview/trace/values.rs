use super::Field;
use recite_runtime::{DialogueArgument, DialogueEffectRequest, preview::PreviewConditionQuery};

pub fn condition(query: &PreviewConditionQuery) -> String {
    call(query.function(), query.arguments())
}
pub fn effect(effect: &DialogueEffectRequest) -> String {
    call(&effect.function, &effect.args)
}
fn call(function: &str, arguments: &[DialogueArgument]) -> String {
    let arguments = arguments.iter().map(argument_text).collect::<Vec<_>>();
    format!("{function}({})", arguments.join(", "))
}
fn argument_text(argument: &DialogueArgument) -> String {
    match argument {
        DialogueArgument::Identifier(value) => value.clone(),
        DialogueArgument::String(value) => format!("{value:?}"),
        DialogueArgument::Integer(value) => value.to_string(),
        DialogueArgument::Float(value) => value.to_string(),
        DialogueArgument::Boolean(value) => value.to_string(),
    }
}
pub(super) fn argument(argument: &DialogueArgument) -> Field<'_> {
    match argument {
        DialogueArgument::Identifier(value) => Field::text("Identifier", value.as_str()),
        DialogueArgument::String(value) => Field::text("String", value.as_str()),
        DialogueArgument::Integer(value) => Field::display("Integer", value),
        DialogueArgument::Float(value) => Field::display("Float", value),
        DialogueArgument::Boolean(value) => Field::display("Boolean", value),
    }
}
