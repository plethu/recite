use recite_core::compiled::{DialogueRef, views::Arguments};
use recite_runtime::ConditionArgument;

use crate::AdapterResult;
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
    pub fn new(dialogue: impl Into<DialogueRef<'a>>) -> AdapterResult<Self> {
        let dialogue = dialogue.into();
        let effects = dialogue
            .effects()
            .iter()
            .map(|effect| {
                let effect = effect?;
                HostCall::new(effect.function, effect.args)
            })
            .collect::<AdapterResult<_>>()?;
        let conditions = dialogue
            .condition_calls()?
            .into_iter()
            .map(|call| HostCall::new(call.function, call.args))
            .collect::<AdapterResult<_>>()?;
        Ok(Self {
            effects,
            conditions,
        })
    }
}

impl<'a> HostCall<'a> {
    fn new(function: &'a str, args: Arguments<'a>) -> AdapterResult<Self> {
        let args = args
            .iter()
            .map(|arg| Ok(TaggedValue::from(ConditionArgument::from(arg?))))
            .collect::<AdapterResult<_>>()?;
        Ok(Self { function, args })
    }
}
