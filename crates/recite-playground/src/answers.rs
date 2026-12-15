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

/// How the reader answers a condition.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Question {
    Toggle,
    Level,
}

impl Question {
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

/// The reader's answer to one condition: yes or no, or a level.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(untagged)]
pub(crate) enum Answer {
    Toggle(bool),
    Level(i64),
}

/// A condition the reader can answer, as the page lists it. A level names the stat it sets: the
/// condition's name without its suffix.
#[derive(Serialize)]
pub(crate) struct Asked<'a> {
    name: &'a str,
    #[serde(flatten)]
    question: Shown<'a>,
}

#[derive(Serialize)]
#[serde(tag = "question", rename_all = "snake_case")]
enum Shown<'a> {
    Toggle,
    Level { stat: &'a str },
}

/// The game's side of the preview: an answer for each condition the reader can set, and the text
/// the scene's bound values read as.
#[derive(Default)]
pub(crate) struct Answers {
    questions: BTreeMap<String, Question>,
    answers: BTreeMap<String, Answer>,
    texts: BTreeSet<String>,
    values: BTreeMap<String, String>,
}

impl Answers {
    /// The conditions a checkbox or a slider can answer. The reader's earlier answers carry over.
    pub(crate) fn for_schema(schema: &ProjectSchema, previous: Self) -> Self {
        let questions = schema
            .conditions
            .iter()
            .filter_map(|(name, definition)| {
                Question::for_condition(name, definition).map(|question| (name.clone(), question))
            })
            .collect();
        Self {
            questions,
            answers: previous.answers,
            texts: BTreeSet::new(),
            values: previous.values,
        }
    }

    /// The text values the compiled scene binds: the ones a text field can answer.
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

    pub(crate) fn questions(&self) -> Vec<Asked<'_>> {
        self.questions
            .iter()
            .map(|(name, question)| Asked {
                name,
                question: match question {
                    Question::Toggle => Shown::Toggle,
                    Question::Level => Shown::Level {
                        stat: name.strip_suffix(LEVEL_SUFFIX).unwrap_or(name),
                    },
                },
            })
            .collect()
    }

    pub(crate) fn texts(&self) -> Vec<String> {
        self.texts.iter().cloned().collect()
    }

    pub(crate) fn set_answers(&mut self, answers: BTreeMap<String, Answer>) {
        self.answers = answers;
    }

    pub(crate) fn set_values(&mut self, values: BTreeMap<String, String>) {
        self.values = values;
    }
}

impl DialogueContext for Answers {
    fn evaluate_condition(
        &self,
        query: ConditionQuery<'_>,
    ) -> Result<ConditionValue, ConditionEvaluationError> {
        let name = query.function();
        let answer = self.answers.get(name).copied();
        let holds = match self.questions.get(name) {
            Some(Question::Toggle) => matches!(answer, Some(Answer::Toggle(true))),
            Some(Question::Level) => {
                let Some(ConditionArgument::Integer(least)) = query.arguments().iter().next()
                else {
                    return Err(ConditionEvaluationError::new(format!(
                        "`{name}` needs a whole number to compare with."
                    )));
                };
                let level = match answer {
                    Some(Answer::Level(level)) => level,
                    _ => 0,
                };
                level >= least
            }
            None => {
                return Err(ConditionEvaluationError::new(format!(
                    "The preview answers yes-or-no conditions with no arguments, and \
                     `…{LEVEL_SUFFIX}` conditions with one whole number, not `{name}`."
                )));
            }
        };
        Ok(ConditionValue::Bool(holds))
    }
}

impl InterpolationValueProvider for Answers {
    /// A text value the reader left out reads as empty; any other kind stays missing.
    fn lookup_value(&self, name: &str) -> Result<Option<ScalarValue>, LocaleError> {
        Ok(self
            .texts
            .contains(name)
            .then(|| ScalarValue::String(self.values.get(name).cloned().unwrap_or_default())))
    }
}
