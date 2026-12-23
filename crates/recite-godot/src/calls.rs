//! Checking what dialogue passes to an effect or condition against its generated type.

use std::collections::BTreeMap;

use recite_runtime::DialogueArgument;

#[cfg(test)]
mod tests;

/// The constants of a type written by `recite schema bindings`.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct CallType {
    /// The effect or condition as dialogue names it.
    pub(crate) name: String,
    pub(crate) parameters: Vec<Parameter>,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Parameter {
    /// The variable that holds the argument.
    pub(crate) field: String,
    pub(crate) accepts: ValueType,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum ValueType {
    String,
    Int,
    Float,
    Bool,
    Enum(EnumNames),
}

/// An enum's numbers in GDScript, by the names dialogue uses.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct EnumNames(BTreeMap<String, i64>);

impl EnumNames {
    pub(crate) fn name(&self, number: i64) -> Option<&str> {
        let mut names = self.0.iter();
        names
            .find(|(_, value)| **value == number)
            .map(|(name, _)| name.as_str())
    }
}

impl FromIterator<(String, i64)> for EnumNames {
    fn from_iter<T: IntoIterator<Item = (String, i64)>>(names: T) -> Self {
        Self(names.into_iter().collect())
    }
}

impl CallType {
    /// The value for each field, or why the arguments don't fit. They don't when the dialogue was
    /// compiled against another version of the schema.
    pub(crate) fn read(
        &self,
        arguments: &[DialogueArgument],
    ) -> Result<Vec<DialogueArgument>, String> {
        if arguments.len() != self.parameters.len() {
            return Err(format!(
                "expected {} arguments, found {}",
                self.parameters.len(),
                arguments.len()
            ));
        }
        let pairs = self.parameters.iter().zip(arguments);
        pairs
            .map(|(parameter, argument)| {
                parameter.accepts.read(argument).ok_or_else(|| {
                    format!("`{}` can't be {}", parameter.field, described(argument))
                })
            })
            .collect()
    }
}

impl ValueType {
    fn read(&self, argument: &DialogueArgument) -> Option<DialogueArgument> {
        match (self, argument) {
            (
                Self::Enum(names),
                DialogueArgument::Identifier(name) | DialogueArgument::String(name),
            ) => names.0.get(name).copied().map(DialogueArgument::Integer),
            (Self::String, DialogueArgument::Identifier(_) | DialogueArgument::String(_))
            | (Self::Int, DialogueArgument::Integer(_))
            | (Self::Float, DialogueArgument::Float(_))
            | (Self::Bool, DialogueArgument::Boolean(_)) => Some(argument.clone()),
            _ => None,
        }
    }
}

fn described(argument: &DialogueArgument) -> String {
    match argument {
        DialogueArgument::Identifier(value) | DialogueArgument::String(value) => {
            format!("`{value}`")
        }
        DialogueArgument::Integer(value) => value.to_string(),
        DialogueArgument::Float(value) => value.to_string(),
        DialogueArgument::Boolean(value) => value.to_string(),
    }
}
