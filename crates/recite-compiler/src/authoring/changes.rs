//! How one build of a scene differs from another, line by line and choice by choice.
//!
//! Every line and choice carries a stable ID, so the two builds are matched by ID rather than by
//! position: moving a line leaves it unchanged, and rewording it keeps its identity.

use std::collections::{BTreeMap, BTreeSet};

use recite_core::compiled::CompiledDialogue;
use recite_core::{ChoiceId, LineId, SpeakerId};

/// The lines and choices a candidate build added, revised or removed since a baseline build.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
#[non_exhaustive]
pub struct DialogueChanges {
    pub lines: Changes<LineId>,
    pub choices: Changes<ChoiceId>,
}

/// Each list is in source order: the candidate's for `added` and `revised`, the baseline's for
/// `removed`.
#[derive(Clone, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub struct Changes<Id> {
    pub added: Vec<Id>,
    /// Kept their ID but changed what a player reads or hears: the text, a plural form, or the
    /// speaker.
    pub revised: Vec<Id>,
    pub removed: Vec<Id>,
}

impl<Id> Default for Changes<Id> {
    fn default() -> Self {
        Self {
            added: Vec::new(),
            revised: Vec::new(),
            removed: Vec::new(),
        }
    }
}

impl<Id> Changes<Id> {
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.added.is_empty() && self.revised.is_empty() && self.removed.is_empty()
    }

    /// The added IDs, then the revised ones: what a player meets that is new to them.
    pub fn added_or_revised(&self) -> impl Iterator<Item = &Id> {
        self.added.iter().chain(&self.revised)
    }
}

impl DialogueChanges {
    /// The changes from `baseline` to `candidate`. A scene that only one side builds has every
    /// line and choice added, or every one removed.
    #[must_use]
    pub fn between(
        baseline: Option<&CompiledDialogue>,
        candidate: Option<&CompiledDialogue>,
    ) -> Self {
        Self {
            lines: compare(
                &baseline.map(line_rows).unwrap_or_default(),
                &candidate.map(line_rows).unwrap_or_default(),
            ),
            choices: compare(
                &baseline.map(choice_rows).unwrap_or_default(),
                &candidate.map(choice_rows).unwrap_or_default(),
            ),
        }
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.lines.is_empty() && self.choices.is_empty()
    }
}

/// What a player reads or hears of one line or choice, which a revision changes.
#[derive(Eq, PartialEq)]
struct Presented<'a> {
    text: &'a str,
    plural: Option<&'a str>,
    speaker: Option<&'a SpeakerId>,
}

fn line_rows(dialogue: &CompiledDialogue) -> Vec<(&LineId, Presented<'_>)> {
    dialogue
        .lines
        .iter()
        .map(|line| {
            let speaker = line
                .speaker
                .and_then(|index| dialogue.speakers.get(index.as_u32() as usize))
                .map(|speaker| &speaker.id);
            let presented = Presented {
                text: &line.authored_source_text,
                plural: line.authored_plural_source_text.as_deref(),
                speaker,
            };
            (&line.id, presented)
        })
        .collect()
}

fn choice_rows(dialogue: &CompiledDialogue) -> Vec<(&ChoiceId, Presented<'_>)> {
    dialogue
        .choices
        .iter()
        .map(|choice| {
            let presented = Presented {
                text: &choice.authored_source_text,
                plural: None,
                speaker: None,
            };
            (&choice.id, presented)
        })
        .collect()
}

fn compare<Id: Clone + Ord>(
    baseline: &[(&Id, Presented<'_>)],
    candidate: &[(&Id, Presented<'_>)],
) -> Changes<Id> {
    let before = baseline
        .iter()
        .map(|(id, row)| (*id, row))
        .collect::<BTreeMap<_, _>>();
    let after = candidate.iter().map(|(id, _)| *id).collect::<BTreeSet<_>>();
    let mut changes = Changes::default();
    for (id, row) in candidate {
        match before.get(id) {
            None => changes.added.push((*id).clone()),
            Some(previous) if *previous != row => changes.revised.push((*id).clone()),
            Some(_) => {}
        }
    }
    changes.removed = baseline
        .iter()
        .filter(|(id, _)| !after.contains(id))
        .map(|(id, _)| (*id).clone())
        .collect();
    changes
}
