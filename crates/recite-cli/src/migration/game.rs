//! The code a game needs for imported dialogue, in a file that belongs to its programmers.
use clap::ValueEnum;
use recite_core::schema::{
    ConditionDefinition, ConditionReturnType, EffectDefinition, ProjectSchema, SchemaTypeDefinition,
};
use recite_import::{ImportedVariable, VariableAccess};

use crate::game_code::{GameFile, HandlerNames, TypeScriptHandler};
use crate::schema_bindings::BindingsError;
use crate::schema_bindings::csharp::unity;
use crate::schema_bindings::gdscript::godot;
use crate::schema_bindings::item::Item;
use crate::schema_bindings::names::{Scope, condition_type, effect_type};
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

    pub(super) const FOLDER: &'static str = "game";

    /// The folder of the handlers that the game's programmers finish.
    pub(crate) const fn handlers(self) -> &'static str {
        match self {
            Self::Unity => "game/Handlers",
            Self::Godot => "game/handlers",
            Self::TypeScript => TypeScriptHandler::FOLDER,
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

pub(crate) struct GameCode {
    pub(super) files: Vec<GameFile>,
    /// How many of the files are handlers that only the game's programmers can finish.
    pub(crate) unfinished_handlers: usize,
    /// The folder they're in.
    pub(crate) handlers: &'static str,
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
    let own = calls.own();
    let mut files = vec![GameFile {
        path: game.calls().to_owned(),
        contents: game.types(schema)?,
    }];
    if !variables.is_empty() {
        files.push(GameFile {
            path: game.state().to_owned(),
            contents: match game {
                Game::Unity => csharp::state(&calls)?,
                Game::Godot => gdscript::state(&calls)?,
                Game::TypeScript => typescript::state(&calls)?,
            },
        });
    }
    if game == Game::Unity && !own.is_empty() {
        files.push(csharp::interface());
    }
    let mut names = match game {
        Game::Unity => HandlerNames::reserving(csharp::INTERFACE),
        Game::Godot | Game::TypeScript => HandlerNames::default(),
    };
    files.extend(own.iter().map(|call| {
        let name = names.claim(call.code_name, &call.type_name);
        match game {
            Game::Unity => csharp::handler(&name, call),
            Game::Godot => gdscript::handler(&name, call),
            Game::TypeScript => typescript::handler(&name, call),
        }
    }));
    Ok(Some(GameCode {
        files,
        unfinished_handlers: own.len(),
        handlers: game.handlers(),
    }))
}

/// A condition or effect that isn't about a variable, so only the game can handle it.
struct OwnCall<'a> {
    name: &'a str,
    code_name: &'a str,
    type_name: String,
    kind: OwnCallKind<'a>,
}

enum OwnCallKind<'a> {
    /// With what it answers when that isn't yes or no.
    Condition(Option<Answer<'a>>),
    Effect,
}

/// The first value of an enum in the schema.
struct Answer<'a> {
    /// The enum's name in code.
    type_name: &'a str,
    value: &'a str,
    /// The value's name in code.
    code_name: &'a str,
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

    /// What only the game can handle.
    fn own(&self) -> Vec<OwnCall<'a>> {
        let conditions = self.conditions().map(|(name, condition)| OwnCall {
            name,
            code_name: condition.code_name.as_deref().unwrap_or(name),
            type_name: condition_type(name, condition),
            kind: OwnCallKind::Condition(self.answer(condition)),
        });
        let effects = self.effects().map(|(name, effect)| OwnCall {
            name,
            code_name: effect.code_name.as_deref().unwrap_or(name),
            type_name: effect_type(name, effect),
            kind: OwnCallKind::Effect,
        });
        conditions
            .chain(effects)
            .filter(|call| self.of(call.name).is_none())
            .collect()
    }

    /// The conditions that a variable answers.
    fn variable_conditions(
        &self,
    ) -> impl Iterator<Item = (&'a str, &'a ConditionDefinition, usize, VariableAccess)> {
        self.conditions().filter_map(|(name, condition)| {
            let (index, access) = self.of(name)?;
            Some((name, condition, index, access))
        })
    }

    /// The effects that change a variable.
    fn variable_effects(
        &self,
    ) -> impl Iterator<Item = (&'a str, &'a EffectDefinition, usize, VariableAccess)> {
        self.effects().filter_map(|(name, effect)| {
            let (index, access) = self.of(name)?;
            Some((name, effect, index, access))
        })
    }

    fn conditions(&self) -> impl Iterator<Item = (&'a str, &'a ConditionDefinition)> {
        let conditions = self.schema.conditions.iter();
        conditions.map(|(name, condition)| (name.as_str(), condition))
    }

    fn effects(&self) -> impl Iterator<Item = (&'a str, &'a EffectDefinition)> {
        let effects = self.schema.effects.iter();
        effects.map(|(name, effect)| (name.as_str(), effect))
    }

    /// What `condition` answers, when that isn't yes or no.
    fn answer(&self, condition: &'a ConditionDefinition) -> Option<Answer<'a>> {
        let ConditionReturnType::Enum(name) = &condition.returns else {
            return None;
        };
        let SchemaTypeDefinition::Enum(definition) = self.schema.types.get(name)?;
        let value = definition.values.iter().next()?;
        Some(Answer {
            type_name: definition.code_name.as_deref().unwrap_or(name),
            value,
            code_name: definition.value_code_names.get(value).unwrap_or(value),
        })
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
        let fallback = cased("variable");
        self.variables
            .iter()
            .map(|variable| {
                let source = Item::Other(format!("variable `{}`", variable.original_name));
                scope.claim_like(&cased(&variable.name), &fallback, &source)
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
