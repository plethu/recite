//! Reading and filling in the GDScript types that `recite schema bindings` writes.

use godot::builtin::{Callable, GString, StringName, VarDictionary, VariantType};
use godot::classes::{Object, Script};
use godot::prelude::*;
use recite_runtime::{ConditionValue, DialogueArgument};

use crate::adapter::{AdapterError, AdapterErrorKind, AdapterResult, ConditionCall};
use crate::calls::{CallType, EnumNames, Parameter, ValueType};
use crate::condition_callable::reported_failure;
use crate::convert::argument_variant;

/// A generated type and the game's callable for it.
#[derive(Clone)]
pub(crate) struct Handler {
    script: Gd<Script>,
    pub(crate) call: CallType,
    callable: Callable,
}

impl Handler {
    /// `None` unless `script` is a generated type whose `name_constant` names it.
    pub(crate) fn new(script: Gd<Script>, name_constant: &str, callable: Callable) -> Option<Self> {
        let constants = Constants::of(&script);
        let call = CallType {
            name: constants.get::<GString>(name_constant)?.to_string(),
            parameters: parameters(&constants.get::<VarDictionary>("PARAMETERS")?)?,
        };
        Some(Self {
            script,
            call,
            callable,
        })
    }

    /// The callable, and its type filled in from `arguments`.
    pub(crate) fn prepare(
        &self,
        arguments: &[DialogueArgument],
    ) -> Result<(Callable, Variant), String> {
        let values = self.call.read(arguments)?;
        if !self.callable.is_valid() {
            return Err("its handler has been freed".to_owned());
        }
        let instance = self.script.clone().call("new", &[]);
        let mut object = instance
            .try_to::<Gd<Object>>()
            .map_err(|error| error.to_string())?;
        for (parameter, value) in self.call.parameters.iter().zip(&values) {
            object.set(&parameter.field, &argument_variant(value));
        }
        Ok((self.callable.clone(), instance))
    }
}

/// A condition's handler, and what it may answer.
pub(crate) struct ConditionHandler {
    pub(crate) handler: Handler,
    returns: ValueType,
}

impl ConditionHandler {
    pub(crate) fn new(script: Gd<Script>, callable: Callable) -> Option<Self> {
        let returns = value_type(&Constants::of(&script).get::<Variant>("RETURNS")?)?;
        let handler = Handler::new(script, "CONDITION", callable)?;
        Some(Self { handler, returns })
    }

    pub(crate) fn evaluate(&self, call: ConditionCall<'_>) -> AdapterResult<ConditionValue> {
        let arguments: Vec<_> = call.arguments().collect();
        let (callable, condition) = self.handler.prepare(&arguments).map_err(|reason| {
            AdapterError::with_detail(AdapterErrorKind::ConditionEvaluationFailed, reason)
        })?;
        let answer = callable.call(&[condition]);
        reported_failure(&answer)?;
        let value = match &self.returns {
            ValueType::Enum(names) => answer
                .try_to::<i64>()
                .ok()
                .and_then(|number| names.name(number))
                .map(|name| ConditionValue::EnumVariant(name.to_owned())),
            _ => answer.try_to::<bool>().ok().map(ConditionValue::Bool),
        };
        value.ok_or_else(|| {
            AdapterError::with_detail(
                AdapterErrorKind::InvalidConditionResult,
                format!("the handler for `{}` returned {answer}", call.function()),
            )
        })
    }
}

struct Constants(VarDictionary);

impl Constants {
    fn of(script: &Gd<Script>) -> Self {
        Self(script.clone().get_script_constant_map())
    }

    fn get<T: FromGodot>(&self, name: &str) -> Option<T> {
        self.0
            .get(&StringName::from(name).to_variant())?
            .try_to()
            .ok()
    }
}

fn parameters(declared: &VarDictionary) -> Option<Vec<Parameter>> {
    let declared = declared.iter_shared();
    declared
        .map(|(field, accepts)| {
            Some(Parameter {
                field: field.try_to::<GString>().ok()?.to_string(),
                accepts: value_type(&accepts)?,
            })
        })
        .collect()
}

/// A Godot type number, or an enum's names by number.
fn value_type(declared: &Variant) -> Option<ValueType> {
    if let Ok(names) = declared.try_to::<VarDictionary>() {
        let names = names.iter_shared().map(|(number, name)| {
            let name = name.try_to::<GString>().ok()?;
            Some((name.to_string(), number.try_to().ok()?))
        });
        return Some(ValueType::Enum(names.collect::<Option<EnumNames>>()?));
    }
    let godot_type = VariantType {
        ord: declared.try_to().ok()?,
    };
    match godot_type {
        VariantType::STRING => Some(ValueType::String),
        VariantType::INT => Some(ValueType::Int),
        VariantType::FLOAT => Some(ValueType::Float),
        VariantType::BOOL => Some(ValueType::Bool),
        _ => None,
    }
}
