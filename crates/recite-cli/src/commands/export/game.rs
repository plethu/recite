//! The code a game needs to play an exported dialogue: a type for each effect and condition, what
//! connects them to the tool's runtime, and a handler for each that the game's programmers finish.
use std::collections::{BTreeMap, BTreeSet};

use clap::ValueEnum;
use recite_core::schema::{ConditionDefinition, EffectDefinition, ProjectSchema};
use recite_import::{CallKind, ExportReport, ExportedCall, ExportedValue};

use crate::schema_bindings::BindingsError;
use crate::schema_bindings::item::Item;
use crate::schema_bindings::names::{Scope, condition_type, effect_type, pascal_case};

mod csharp;
mod typescript;

#[derive(Clone, Copy, Debug, Eq, PartialEq, ValueEnum)]
pub(crate) enum ExportGame {
    Unity,
    #[value(name = "typescript")]
    TypeScript,
}

/// What plays the exported dialogue in the game.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Runtime {
    /// Ink's own, in C#.
    Ink,
    Inkjs,
    /// Yarn Spinner's own, in Unity.
    YarnSpinner,
}

pub(super) struct GameFile {
    pub(super) path: String,
    pub(super) contents: String,
}

/// The files that connect the dialogue and the ones for the game's programmers.
pub(super) struct GameCode {
    /// Written again by every export.
    pub(super) bindings: GameFile,
    pub(super) handlers: Vec<GameFile>,
}

/// The code for what `report`'s dialogue uses, or none when it uses nothing of the game's.
pub(super) fn code(
    runtime: Runtime,
    schema: &ProjectSchema,
    report: &ExportReport,
) -> Result<Option<GameCode>, BindingsError> {
    if report.calls.is_empty() && report.values.is_empty() {
        return Ok(None);
    }
    let dialogue = Dialogue::new(schema, report);
    let code = match runtime {
        Runtime::Ink => csharp::code(csharp::Library::Ink, &dialogue)?,
        Runtime::YarnSpinner => csharp::code(csharp::Library::YarnSpinner, &dialogue)?,
        Runtime::Inkjs => typescript::code(&dialogue)?,
    };
    Ok(Some(code))
}

/// An effect or condition the dialogue uses.
struct Call<'a, Definition> {
    name: &'a str,
    exported_name: &'a str,
    definition: &'a Definition,
}

struct Dialogue<'a> {
    schema: &'a ProjectSchema,
    effects: Vec<Call<'a, EffectDefinition>>,
    conditions: Vec<Call<'a, ConditionDefinition>>,
    values: &'a [ExportedValue],
}

impl<'a> Dialogue<'a> {
    fn new(schema: &'a ProjectSchema, report: &'a ExportReport) -> Self {
        Self {
            schema,
            effects: calls(&schema.effects, &report.calls, CallKind::Effect),
            conditions: calls(&schema.conditions, &report.calls, CallKind::Condition),
            values: &report.values,
        }
    }

    fn has_calls(&self) -> bool {
        !(self.effects.is_empty() && self.conditions.is_empty())
    }

    /// The name of each value in code. One that's taken gets a number.
    fn value_names(
        &self,
        mut scope: Scope,
        cased: impl Fn(&str) -> String,
    ) -> Result<Vec<String>, BindingsError> {
        let fallback = cased("value");
        let names = self.values.iter().map(|value| {
            let source = Item::Other(format!("placeholder `{}`", value.name));
            scope.claim_like(&cased(&value.name), &fallback, &source)
        });
        names.collect()
    }
}

fn calls<'a, Definition>(
    definitions: &'a BTreeMap<String, Definition>,
    exported: &'a [ExportedCall],
    kind: CallKind,
) -> Vec<Call<'a, Definition>> {
    let names = exported
        .iter()
        .filter(|call| call.kind == kind)
        .map(|call| (call.name.as_str(), call.exported_name.as_str()))
        .collect::<BTreeMap<_, _>>();
    let calls = definitions.iter().filter_map(|(name, definition)| {
        Some(Call {
            name,
            exported_name: names.get(name.as_str())?,
            definition,
        })
    });
    calls.collect()
}

impl Call<'_, EffectDefinition> {
    fn type_name(&self) -> String {
        effect_type(self.name, self.definition)
    }

    fn code_name(&self) -> &str {
        self.definition.code_name.as_deref().unwrap_or(self.name)
    }

    fn item(&self) -> Item {
        Item::Effect(self.name.to_owned())
    }
}

impl Call<'_, ConditionDefinition> {
    fn type_name(&self) -> String {
        condition_type(self.name, self.definition)
    }

    fn code_name(&self) -> &str {
        self.definition.code_name.as_deref().unwrap_or(self.name)
    }

    fn item(&self) -> Item {
        Item::Condition(self.name.to_owned())
    }
}

/// Names for the handlers, which are files too, so no two can differ only by case.
#[derive(Default)]
struct HandlerNames {
    taken: BTreeSet<String>,
}

impl HandlerNames {
    /// `GiveHandler` for `give`, or `GiveEffectHandler` when a condition has that name already.
    fn claim(&mut self, code_name: &str, type_name: &str) -> String {
        let full = format!("{type_name}Handler");
        let short = std::iter::once(format!("{}Handler", pascal_case(code_name)));
        let mut names = short
            .chain(std::iter::once(full.clone()))
            .chain((2..).map(|number| format!("{full}{number}")));
        names
            .find(|name| self.taken.insert(name.to_lowercase()))
            .unwrap_or(full)
    }
}
