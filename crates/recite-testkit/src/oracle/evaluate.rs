//! Condition evaluation and effect projection for the reference interpreter.

use recite_core::ast::{self, Argument, ConditionExpression, Effect};

use super::OracleSession;
use crate::host_state::HostValue;
use crate::observation::{EffectObservation, Rejection};

impl OracleSession<'_> {
    pub(super) fn condition(&self, expression: &ConditionExpression) -> Result<bool, Rejection> {
        match expression {
            ConditionExpression::Call(call) => match self.call(call)? {
                HostValue::Bool(value) => Ok(value),
                HostValue::Variant(_) => {
                    Err(Rejection::Other("condition returned a variant".into()))
                }
            },
            ConditionExpression::And(group) => {
                let mut all = true;
                for operand in &group.expressions {
                    all &= self.condition(operand)?;
                }
                Ok(all)
            }
            ConditionExpression::Or(group) => {
                let mut any = false;
                for operand in &group.expressions {
                    any |= self.condition(operand)?;
                }
                Ok(any)
            }
            ConditionExpression::Not(unary) => Ok(!self.condition(&unary.expression)?),
            ConditionExpression::Grouped(unary) => self.condition(&unary.expression),
        }
    }

    pub(super) fn call(&self, call: &ast::ConditionCall) -> Result<HostValue, Rejection> {
        let args: Vec<String> = call
            .args
            .iter()
            .map(|given| argument(&given.value))
            .collect();
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        self.host
            .value(&call.function, &args)
            .ok_or_else(|| Rejection::Other(format!("no value for {}", call.function)))
    }
}

pub(crate) fn effect_observation(effect: &Effect) -> EffectObservation {
    EffectObservation {
        mode: effect.mode,
        function: effect.function.clone(),
        args: effect
            .args
            .iter()
            .map(|given| argument(&given.value))
            .collect(),
    }
}

fn argument(argument: &Argument) -> String {
    match argument {
        Argument::Identifier(value) => value.clone(),
        Argument::Value(value) => format!("{value:?}"),
    }
}
