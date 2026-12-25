use recite_core::compiled::{CompiledArgument, CompiledDialogue};
use recite_runtime::DialogueArgument;
use serde::Serialize;

use super::TaggedValue;

/// The effects and conditions a compiled asset uses, so a host can check it handles them.
#[derive(Serialize)]
#[cfg_attr(
    feature = "typescript",
    derive(ts_rs::TS),
    ts(rename = "DialogueCalls")
)]
pub struct HostCalls<'a> {
    effects: Vec<HostCall<'a>>,
    conditions: Vec<HostCall<'a>>,
}

/// One use of an effect or condition, with its arguments as a condition handler receives them.
#[derive(Serialize)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(rename = "DialogueCall"))]
struct HostCall<'a> {
    function: &'a str,
    args: Vec<TaggedValue>,
}

impl<'a> HostCalls<'a> {
    #[must_use]
    pub fn new(dialogue: &'a CompiledDialogue) -> Self {
        let effects = dialogue.effects.iter();
        let conditions = dialogue.condition_calls().into_iter();
        Self {
            effects: effects
                .map(|effect| HostCall::new(&effect.function, &effect.args))
                .collect(),
            conditions: conditions
                .map(|call| HostCall::new(&call.function, &call.args))
                .collect(),
        }
    }
}

impl<'a> HostCall<'a> {
    fn new(function: &'a str, args: &[CompiledArgument]) -> Self {
        let args = args.iter().map(DialogueArgument::from);
        Self {
            function,
            args: args.map(TaggedValue::from).collect(),
        }
    }
}
