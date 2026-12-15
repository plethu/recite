use std::collections::{BTreeMap, BTreeSet};

use recite_core::{
    ScalarValue,
    ast::InterpolationType,
    compiled::{CompiledDialogue, CompiledInterpolationBinding},
    schema::{ConditionReturnType, ProjectSchema},
};
use recite_runtime::{
    ConditionEvaluationError, ConditionQuery, ConditionValue, DialogueContext,
    localisation::{InterpolationValueProvider, LocaleError},
};

/// The game's side of the preview: a yes or no for each condition the reader can toggle, and the
/// text the scene's bound values read as.
#[derive(Default)]
pub(crate) struct Answers {
    toggles: BTreeSet<String>,
    conditions: BTreeMap<String, bool>,
    texts: BTreeSet<String>,
    values: BTreeMap<String, String>,
}

impl Answers {
    /// Conditions that return a boolean and take no arguments: the ones a checkbox can answer.
    /// The reader's earlier answers carry over.
    pub(crate) fn for_schema(schema: &ProjectSchema, previous: Self) -> Self {
        let toggles = schema
            .conditions
            .iter()
            .filter(|(_, definition)| {
                definition.params.is_empty() && definition.returns == ConditionReturnType::Bool
            })
            .map(|(name, _)| name.clone())
            .collect();
        Self {
            toggles,
            conditions: previous.conditions,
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

    pub(crate) fn toggles(&self) -> Vec<String> {
        self.toggles.iter().cloned().collect()
    }

    pub(crate) fn texts(&self) -> Vec<String> {
        self.texts.iter().cloned().collect()
    }

    pub(crate) fn set_conditions(&mut self, conditions: BTreeMap<String, bool>) {
        self.conditions = conditions;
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
        if !self.toggles.contains(name) {
            return Err(ConditionEvaluationError::new(format!(
                "The preview answers only yes-or-no conditions without arguments, not `{name}`."
            )));
        }
        Ok(ConditionValue::Bool(
            self.conditions.get(name).copied().unwrap_or_default(),
        ))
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
