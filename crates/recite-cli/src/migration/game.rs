//! The code a game needs for imported dialogue, in a file that belongs to its programmers.
use clap::ValueEnum;
use recite_core::schema::{
    ConditionDefinition, ConditionReturnType, EffectDefinition, ProjectSchema, SchemaTypeDefinition,
};
use recite_import::{ImportedVariable, VariableAccess};

use crate::schema_bindings::BindingsError;
use crate::schema_bindings::csharp::unity;
use crate::schema_bindings::gdscript::godot;
use crate::schema_bindings::item::Item;
use crate::schema_bindings::names::Scope;
use crate::schema_bindings::typescript::typescript as typescript_types;

mod code_names;
mod csharp;
mod gdscript;
mod typescript;

pub(super) use code_names::add_code_names;

#[derive(Clone, Copy, Debug, Eq, PartialEq, ValueEnum)]
pub(crate) enum Game {
    Unity,
    Godot,
    #[value(name = "typescript")]
    TypeScript,
}

impl Game {
    pub(super) const ALL: [Self; 3] = [Self::Unity, Self::Godot, Self::TypeScript];

    /// The tool's own name, which stays the same in every language.
    pub(super) const fn tool(self) -> &'static str {
        match self {
            Self::Unity => "Unity",
            Self::Godot => "Godot",
            Self::TypeScript => "TypeScript",
        }
    }

    /// Its table under `[bindings]`.
    pub(super) const fn table(self) -> &'static str {
        match self {
            Self::Unity => "unity",
            Self::Godot => "godot",
            Self::TypeScript => "typescript",
        }
    }

    /// The types written from the schema.
    pub(super) const fn calls(self) -> &'static str {
        match self {
            Self::Unity => "game/DialogueCalls.cs",
            Self::Godot => "game/dialogue_calls.gd",
            Self::TypeScript => "game/dialogue-calls.ts",
        }
    }

    /// Keeps Unity's own types, such as `Time`, apart from a type for the dialogue.
    pub(super) const fn namespace(self) -> Option<&'static str> {
        match self {
            Self::Unity => Some("DialogueCalls"),
            Self::Godot | Self::TypeScript => None,
        }
    }

    fn types(self, schema: &ProjectSchema) -> Result<String, BindingsError> {
        match self {
            Self::Unity => unity(schema, self.namespace()),
            Self::Godot => godot(schema, self.calls()),
            Self::TypeScript => typescript_types(schema),
        }
    }

    const fn state(self) -> &'static str {
        match self {
            Self::Unity => "game/DialogueState.cs",
            Self::Godot => "game/dialogue_state.gd",
            Self::TypeScript => "game/dialogue-state.ts",
        }
    }
}

/// What became of the code for the game.
pub(crate) enum GameOutcome {
    NotAsked,
    /// Without a schema, nothing says what the code should be.
    NoSchema,
    /// The dialogue asks nothing of the game.
    NotNeeded,
    Written(GameCode),
}

/// A file for the game's own programmers, which Recite writes once.
pub(crate) struct GameCode {
    pub(crate) path: &'static str,
    pub(super) text: String,
    /// The types it uses, which Recite writes again when the schema changes.
    pub(super) types: String,
    /// How many conditions and effects only the game can write.
    pub(crate) gaps: usize,
}

/// Whether the dialogue asks anything of the game.
pub(super) fn is_needed(schema: &ProjectSchema, variables: &[ImportedVariable]) -> bool {
    !(schema.conditions.is_empty() && schema.effects.is_empty() && variables.is_empty())
}

/// The code for `schema`'s conditions and effects, or none when the dialogue asks nothing of the
/// game.
pub(super) fn code(
    game: Game,
    schema: &ProjectSchema,
    variables: &[ImportedVariable],
) -> Result<Option<GameCode>, BindingsError> {
    if !is_needed(schema, variables) {
        return Ok(None);
    }
    let calls = Calls { schema, variables };
    let text = match game {
        Game::Unity => csharp::state(&calls)?,
        Game::Godot => gdscript::state(&calls)?,
        Game::TypeScript => typescript::state(&calls)?,
    };
    Ok(Some(GameCode {
        path: game.state(),
        text,
        types: game.types(schema)?,
        gaps: calls.gaps(),
    }))
}

/// What the dialogue calls, and the variables that some of it stands for.
struct Calls<'a> {
    schema: &'a ProjectSchema,
    variables: &'a [ImportedVariable],
}

impl<'a> Calls<'a> {
    /// The variable that `function` asks about or changes, by its place in the list.
    fn of(&self, function: &str) -> Option<(usize, VariableAccess)> {
        self.variables
            .iter()
            .enumerate()
            .find_map(|(index, variable)| {
                let mut functions = variable.functions.iter();
                let function = functions.find(|known| known.name == function)?;
                Some((index, function.access))
            })
    }

    /// How many conditions and effects aren't about a variable.
    fn gaps(&self) -> usize {
        let functions = self.schema.conditions.keys();
        functions
            .chain(self.schema.effects.keys())
            .filter(|name| self.of(name).is_none())
            .count()
    }

    fn conditions(&self) -> impl Iterator<Item = (&'a str, &'a ConditionDefinition)> {
        let conditions = self.schema.conditions.iter();
        conditions.map(|(name, condition)| (name.as_str(), condition))
    }

    fn effects(&self) -> impl Iterator<Item = (&'a str, &'a EffectDefinition)> {
        let effects = self.schema.effects.iter();
        effects.map(|(name, effect)| (name.as_str(), effect))
    }

    /// The type of `condition`'s answer and the name code has for one of its values, when it isn't
    /// yes or no.
    fn answer(&self, condition: &'a ConditionDefinition) -> Option<(&'a str, &'a str)> {
        let ConditionReturnType::Enum(name) = &condition.returns else {
            return None;
        };
        let SchemaTypeDefinition::Enum(definition) = self.schema.types.get(name)?;
        let value = definition.values.iter().next()?;
        let value = definition.value_code_names.get(value).unwrap_or(value);
        Some((definition.code_name.as_deref().unwrap_or(name), value))
    }

    fn shown(&self) -> impl Iterator<Item = (usize, &'a ImportedVariable)> {
        let variables = self.variables.iter().enumerate();
        variables.filter(|(_, variable)| variable.is_shown)
    }

    /// The name of each variable in code. One that's taken gets a number.
    fn names(
        &self,
        mut scope: Scope,
        cased: impl Fn(&str) -> String,
    ) -> Result<Vec<String>, BindingsError> {
        self.variables
            .iter()
            .map(|variable| {
                let mut name = cased(&variable.name);
                let source = Item::Other(format!("variable `{}`", variable.original_name));
                let mut number = 1;
                loop {
                    let candidate = match number {
                        1 => name.clone(),
                        _ => format!("{name}_{number}"),
                    };
                    match scope.claim(candidate, source.clone()) {
                        Err(BindingsError::Clash { .. }) => number += 1,
                        Err(BindingsError::NoName { .. } | BindingsError::Letter { .. }) => {
                            name = cased("variable");
                        }
                        claimed => return claimed,
                    }
                }
            })
            .collect()
    }
}

/// What `access` is in code. `value` is the function's argument.
fn expression(access: VariableAccess, variable: &str, value: &str, equals: &str) -> String {
    let operator = match access {
        VariableAccess::IsTrue => return variable.to_owned(),
        VariableAccess::Over => ">",
        VariableAccess::AtLeast => ">=",
        VariableAccess::Under => "<",
        VariableAccess::AtMost => "<=",
        VariableAccess::Set => "=",
        VariableAccess::Change => "+=",
        VariableAccess::Is => equals,
    };
    format!("{variable} {operator} {value}")
}
