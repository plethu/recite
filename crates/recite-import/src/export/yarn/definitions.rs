//! What the game defines for the exported dialogue: its functions, commands and variables. Yarn
//! Spinner won't compile a script that uses a function or variable nothing declares.
use std::collections::BTreeMap;

use recite_core::ScalarValue;
use recite_core::ast::{Argument, InterpolationType};
use recite_core::schema::{ParameterDefinition, SchemaTypeRef};
use serde::Serialize;

const DEFINITIONS_VERSION: u32 = 2;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum YarnType {
    Bool,
    Number,
    String,
    Any,
}

impl YarnType {
    fn of_argument(argument: &Argument) -> Self {
        match argument {
            Argument::Identifier(_) | Argument::Value(ScalarValue::String(_)) => Self::String,
            Argument::Value(ScalarValue::Integer(_) | ScalarValue::Float(_)) => Self::Number,
            Argument::Value(ScalarValue::Boolean(_)) => Self::Bool,
        }
    }

    fn of_schema(type_ref: &SchemaTypeRef) -> Self {
        match type_ref {
            SchemaTypeRef::String
            | SchemaTypeRef::Symbol
            | SchemaTypeRef::Speaker
            | SchemaTypeRef::Enum(_)
            | SchemaTypeRef::Registry(_) => Self::String,
            SchemaTypeRef::Int | SchemaTypeRef::Float => Self::Number,
            SchemaTypeRef::Bool => Self::Bool,
            SchemaTypeRef::Array(_) => Self::Any,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
struct Parameter {
    name: String,
    #[serde(rename = "type")]
    yarn_type: YarnType,
    /// Set for a parameter some calls leave out, which Yarn only allows when it has a default.
    #[serde(rename = "defaultValue", skip_serializing_if = "Option::is_none")]
    default_value: Option<&'static str>,
}

impl Parameter {
    const fn new(name: String, yarn_type: YarnType) -> Self {
        Self {
            name,
            yarn_type,
            default_value: None,
        }
    }
}

/// A call's parameters: the schema's, or what its arguments show without one.
pub(super) struct Call<'a> {
    pub(super) args: &'a [&'a Argument],
    pub(super) params: Option<&'a [ParameterDefinition]>,
}

impl Call<'_> {
    fn parameters(&self) -> Vec<Parameter> {
        match self.params {
            Some(params) => params
                .iter()
                .map(|param| {
                    Parameter::new(param.name.clone(), YarnType::of_schema(&param.type_ref))
                })
                .collect(),
            None => self
                .args
                .iter()
                .enumerate()
                .map(|(index, argument)| {
                    let name = format!("value{}", index + 1);
                    Parameter::new(name, YarnType::of_argument(argument))
                })
                .collect(),
        }
    }
}

#[derive(Default)]
pub(super) struct Definitions {
    functions: BTreeMap<String, (Vec<Parameter>, YarnType)>,
    commands: BTreeMap<String, Vec<Parameter>>,
    variables: BTreeMap<String, InterpolationType>,
}

#[derive(Serialize)]
struct Wire<'a> {
    version: u32,
    functions: Vec<Function<'a>>,
    commands: Vec<Command<'a>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Function<'a> {
    yarn_name: &'a str,
    parameters: &'a [Parameter],
    #[serde(rename = "return")]
    returns: Returns,
}

#[derive(Serialize)]
struct Returns {
    #[serde(rename = "type")]
    yarn_type: YarnType,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Command<'a> {
    yarn_name: &'a str,
    parameters: &'a [Parameter],
}

impl Definitions {
    pub(super) fn function(&mut self, name: &str, call: &Call<'_>, returns: YarnType) {
        let seen = call.parameters();
        self.functions
            .entry(name.to_owned())
            .and_modify(|(known, _)| merge(known, &seen))
            .or_insert((seen, returns));
    }

    pub(super) fn command(&mut self, name: &str, call: &Call<'_>) {
        let seen = call.parameters();
        self.commands
            .entry(name.to_owned())
            .and_modify(|known| merge(known, &seen))
            .or_insert(seen);
    }

    /// Whether this is the first use to show the variable's type. Another type wins over the string
    /// that a placeholder without a schema is read as.
    pub(super) fn variable(&mut self, name: &str, value_type: InterpolationType) -> bool {
        match self.variables.get_mut(name) {
            Some(known) if *known == InterpolationType::String && *known != value_type => {
                *known = value_type;
                true
            }
            Some(_) => false,
            None => {
                self.variables.insert(name.to_owned(), value_type);
                true
            }
        }
    }

    /// The `.ysls.json` file Yarn's compiler and editors read, when anything is defined.
    pub(super) fn to_json(&self) -> Option<String> {
        if self.functions.is_empty() && self.commands.is_empty() {
            return None;
        }
        Some(crate::export::json(&Wire {
            version: DEFINITIONS_VERSION,
            functions: self
                .functions
                .iter()
                .map(|(yarn_name, (parameters, returns))| Function {
                    yarn_name,
                    parameters,
                    returns: Returns {
                        yarn_type: *returns,
                    },
                })
                .collect(),
            commands: self
                .commands
                .iter()
                .map(|(yarn_name, parameters)| Command {
                    yarn_name,
                    parameters,
                })
                .collect(),
        }))
    }

    /// A node that declares every variable, with an empty value for the game to replace.
    pub(super) fn variables_node(&self, title: impl FnOnce() -> String) -> Option<String> {
        if self.variables.is_empty() {
            return None;
        }
        let mut declarations = String::new();
        for (name, value_type) in &self.variables {
            let value = match value_type {
                InterpolationType::String => "\"\"",
                InterpolationType::Integer => "0",
                InterpolationType::Float => "0.0",
                InterpolationType::Boolean => "false",
            };
            declarations.extend(["<<declare $", name, " = ", value, ">>\n"]);
        }
        Some(format!("title: {}\n---\n{declarations}===\n", title()))
    }
}

/// Keeps what calls to one function agree on: `any` for a parameter they give different types, and
/// a default for one they don't all have.
fn merge(known: &mut Vec<Parameter>, seen: &[Parameter]) {
    let shared = known.len().min(seen.len());
    known.extend_from_slice(&seen[shared..]);
    for (index, parameter) in known.iter_mut().enumerate() {
        if index >= shared {
            parameter.default_value = Some("");
        } else if parameter.yarn_type != seen[index].yarn_type {
            parameter.yarn_type = YarnType::Any;
        }
    }
}
