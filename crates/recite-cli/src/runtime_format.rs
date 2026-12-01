use recite_fixture::format_argument;
use recite_runtime::{ConditionArgument, DialogueArgument, DialogueEffectRequest};
use recite_ui::UiArg;

use crate::i18n::{Messages, MsgId};

/// An effect as the reader sees it: `function(args)`.
pub(crate) fn effect_call(effect: &DialogueEffectRequest, messages: &Messages) -> String {
    messages.format(
        MsgId::RunEffect,
        [
            ("function", UiArg::from(effect.function.clone())),
            ("args", UiArg::from(format_effect_arguments(&effect.args))),
        ],
    )
}

pub(crate) fn format_effect_arguments(arguments: &[DialogueArgument]) -> String {
    let arguments = arguments
        .iter()
        .map(ConditionArgument::from)
        .map(format_argument)
        .collect::<Vec<_>>()
        .join(", ");
    format!("({arguments})")
}
