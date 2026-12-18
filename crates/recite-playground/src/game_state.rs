use std::collections::{BTreeMap, BTreeSet};

use recite_core::{
    ScalarValue,
    ast::InterpolationType,
    compiled::{CompiledDialogue, CompiledInterpolationBinding},
    schema::{ConditionDefinition, ConditionReturnType, ProjectSchema, SchemaTypeRef},
};
use recite_runtime::{
    ConditionArgument, ConditionEvaluationError, ConditionQuery, ConditionValue, DialogueContext,
    localisation::{InterpolationValueProvider, LocaleError},
};
use serde::{Deserialize, Serialize};

/// A yes-or-no condition named like this, taking one integer, compares it with a level the reader
/// sets, as a game compares a stat: `skill_at_least(3)` holds when the level is 3 or more.
const LEVEL_SUFFIX: &str = "_at_least";

/// The control the reader sets a condition with.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Control {
    Toggle,
    Level,
}

impl Control {
    fn for_condition(name: &str, definition: &ConditionDefinition) -> Option<Self> {
        if definition.returns != ConditionReturnType::Bool {
            return None;
        }
        match definition.params.as_slice() {
            [] => Some(Self::Toggle),
            [param] if param.type_ref == SchemaTypeRef::Int && name.ends_with(LEVEL_SUFFIX) => {
                Some(Self::Level)
            }
            _ => None,
        }
    }
}

/// The reader's value for one condition: yes or no, or a level.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(untagged)]
pub(crate) enum ReaderValue {
    Toggle(bool),
    Level(i64),
}

/// A condition the reader can set, as the page lists it. A level names the stat it sets: the
/// condition's name without its suffix.
#[derive(Serialize)]
pub(crate) struct Listed<'a> {
    name: &'a str,
    #[serde(flatten)]
    control: Shown<'a>,
}

#[derive(Serialize)]
#[serde(tag = "control", rename_all = "snake_case")]
enum Shown<'a> {
    Toggle,
    Level { stat: &'a str },
}

/// The game's side of the preview: a value for each condition the reader can set, and the text
/// the scene's bound values read as.
#[derive(Default)]
pub(crate) struct GameState {
    controls: BTreeMap<String, Control>,
    conditions: BTreeMap<String, ReaderValue>,
    texts: BTreeSet<String>,
    values: BTreeMap<String, String>,
}

impl GameState {
    /// The conditions a checkbox or a slider can set. The reader's earlier values carry over.
    pub(crate) fn for_schema(schema: &ProjectSchema, previous: Self) -> Self {
        let controls = schema
            .conditions
            .iter()
            .filter_map(|(name, definition)| {
                Control::for_condition(name, definition).map(|control| (name.clone(), control))
            })
            .collect();
        Self {
            controls,
            conditions: previous.conditions,
            texts: BTreeSet::new(),
            values: previous.values,
        }
    }

    /// The text values the compiled scene binds: the ones a text field can set.
    pub(crate) fn bind(&mut self, dialogue: &CompiledDialogue) {
        let lines = dialogue
            .lines
            .iter()
            .map(|line| &line.interpolation_bindings);
        let choices = dialogue
            .choices
            .iter()
            .map(|choice| &choice.interpolation_bindings);
        self.texts = lines
            .chain(choices)
            .flatten()
            .filter(|binding| binding.value_type == InterpolationType::String)
            .map(|CompiledInterpolationBinding { value, .. }| value.clone())
            .collect();
    }

    pub(crate) fn controls(&self) -> Vec<Listed<'_>> {
        self.controls
            .iter()
            .map(|(name, control)| Listed {
                name,
                control: match control {
                    Control::Toggle => Shown::Toggle,
                    Control::Level => Shown::Level {
                        stat: name.trim_suffix(LEVEL_SUFFIX),
                    },
                },
            })
            .collect()
    }

    pub(crate) fn texts(&self) -> Vec<String> {
        self.texts.iter().cloned().collect()
    }

    pub(crate) fn set_conditions(&mut self, conditions: BTreeMap<String, ReaderValue>) {
        self.conditions = conditions;
    }

    pub(crate) fn set_values(&mut self, values: BTreeMap<String, String>) {
        self.values = values;
    }
}

impl DialogueContext for GameState {
    fn evaluate_condition(
        &self,
        query: ConditionQuery<'_>,
    ) -> Result<ConditionValue, ConditionEvaluationError> {
        let name = query.function();
        let value = self.conditions.get(name).copied();
        let holds = match self.controls.get(name) {
            Some(Control::Toggle) => matches!(value, Some(ReaderValue::Toggle(true))),
            Some(Control::Level) => {
                let Some(ConditionArgument::Integer(least)) = query.arguments().iter().next()
                else {
                    return Err(ConditionEvaluationError::new(format!(
                        "`{name}` needs a whole number to compare with."
                    )));
                };
                let level = match value {
                    Some(ReaderValue::Level(level)) => level,
                    _ => 0,
                };
                level >= least
            }
            None => {
                return Err(ConditionEvaluationError::new(format!(
                    "The preview evaluates yes-or-no conditions with no arguments, and \
                     `…{LEVEL_SUFFIX}` conditions with one whole number, not `{name}`."
                )));
            }
        };
        Ok(ConditionValue::Bool(holds))
    }
}

impl InterpolationValueProvider for GameState {
    /// A text value the reader left out reads as empty; any other kind stays missing.
    fn lookup_value(&self, name: &str) -> Result<Option<ScalarValue>, LocaleError> {
        Ok(self
            .texts
            .contains(name)
            .then(|| ScalarValue::String(self.values.get(name).cloned().unwrap_or_default())))
    }
}
