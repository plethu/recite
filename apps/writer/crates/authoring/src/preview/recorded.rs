//! A finished run as a fixture that plays it again.
use super::Preview;
use recite_fixture::{FixtureDocument, Take};
use recite_runtime::{localisation::InterpolationValues, preview::PreviewEvent};
use std::collections::BTreeSet;

pub struct RecordedRun {
    block: String,
    take: Take,
    values: InterpolationValues,
}

impl RecordedRun {
    pub fn block(&self) -> &str {
        &self.block
    }

    pub fn fixture(&self, scene: &str) -> String {
        let mut document = FixtureDocument::default();
        document.name_scene(scene);
        document.record(&self.take);
        for (name, value) in &self.values {
            document.give_value(name, value);
        }
        document.to_string()
    }
}

impl Preview {
    pub(crate) fn recorded(&self) -> Option<RecordedRun> {
        Some(RecordedRun {
            block: self.block.clone()?,
            take: Take::of_run(self.events()),
            values: self.shown_values(),
        })
    }

    /// The values bound in the source of every line and reply shown. A translation can leave one
    /// out, but the fixture plays the source.
    fn shown_values(&self) -> InterpolationValues {
        let mut lines = BTreeSet::new();
        let mut choices = BTreeSet::new();
        for event in self.events() {
            match event {
                PreviewEvent::Line(line) => {
                    lines.insert(&line.id);
                }
                PreviewEvent::Prompt(prompt) => {
                    lines.extend(prompt.line().map(|line| &line.id));
                    choices.extend(prompt.choices().iter().map(|choice| &choice.id));
                }
                _ => {}
            }
        }
        let asset = self.session.borrow_owner();
        let lines = asset.lines.iter().filter(|line| lines.contains(&line.id));
        let choices = asset
            .choices
            .iter()
            .filter(|choice| choices.contains(&choice.id));
        lines
            .flat_map(|line| &line.interpolation_bindings)
            .chain(choices.flat_map(|choice| &choice.interpolation_bindings))
            .filter_map(|binding| self.values.get_key_value(&binding.value))
            .map(|(name, value)| (name.clone(), value.clone()))
            .collect()
    }
}
