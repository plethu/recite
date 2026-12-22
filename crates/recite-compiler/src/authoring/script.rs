//! A project's dialogue as a script people read: blocks in order, each line with its speaker,
//! direction and ID, and the branches, effects and jumps between them as cues.
//!
//! Built from a compiled asset, so it shows what the game plays. Callers own rendering and I/O.

mod builder;
pub(super) mod conditions;
mod stats;
mod translations;

use std::collections::{BTreeMap, BTreeSet};

use recite_core::ast::EffectMode;
use recite_core::compiled::CompiledDialogue;
use recite_core::po::PoDocument;
use recite_core::schema::ProjectSchema;

use builder::Builder;

pub use stats::{READ_ALOUD_WORDS_PER_MINUTE, ScriptStats, SpeakerWords, Stretch, WordCount};

/// A project's blocks as a script, in compiled block order.
#[derive(Clone, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub struct Script {
    pub blocks: Vec<ScriptBlock>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub struct ScriptBlock {
    pub id: String,
    pub location: ScriptLocation,
    pub entries: Vec<ScriptEntry>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub struct ScriptLocation {
    pub file: String,
    pub line: u32,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ScriptEntry {
    Line(ScriptLine),
    /// Choices offered together, after the line that asks them if there is one.
    Prompt {
        line: Option<ScriptLine>,
        choices: Vec<ScriptChoice>,
    },
    If {
        condition: String,
        then: Vec<ScriptEntry>,
        otherwise: Vec<ScriptEntry>,
    },
    Match {
        condition: String,
        arms: Vec<ScriptArm>,
    },
    Effect {
        call: String,
        mode: EffectMode,
    },
    Jump(ScriptTarget),
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ScriptTarget {
    Block(String),
    End,
}

#[derive(Clone, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub struct ScriptArm {
    /// The enum case, or `None` for the wildcard arm.
    pub case: Option<String>,
    pub entries: Vec<ScriptEntry>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub struct ScriptLine {
    pub id: String,
    pub speaker: Option<ScriptSpeaker>,
    pub wording: Wording,
    /// The project's direction keys present on the line, in declared key order.
    pub direction: Vec<(String, String)>,
    pub location: ScriptLocation,
}

#[derive(Clone, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub struct ScriptChoice {
    pub id: String,
    pub wording: Wording,
    /// The `requires=` condition that shows the choice as unavailable when it fails.
    pub requires: Option<String>,
    pub target: ScriptTarget,
    pub location: ScriptLocation,
}

#[derive(Clone, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub struct ScriptSpeaker {
    pub id: String,
    /// The schema's display name, when it gives one.
    pub name: Option<String>,
}

impl ScriptSpeaker {
    #[must_use]
    pub fn label(&self) -> &str {
        self.name.as_deref().unwrap_or(&self.id)
    }
}

/// The words of a line or choice in the script's language: one form, or the plural forms.
#[derive(Clone, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub struct Wording {
    pub forms: Vec<String>,
    pub language: WordingLanguage,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum WordingLanguage {
    /// The project's source language.
    Source,
    /// A translation that matches the current source.
    Translated,
    /// The source, standing in for a translation that is missing or older than the source.
    Untranslated,
}

/// What [`script`] reads besides the compiled dialogue.
#[derive(Clone, Copy, Debug, Default)]
#[non_exhaustive]
pub struct ScriptSources<'a> {
    pub schema: Option<&'a ProjectSchema>,
    pub direction_keys: &'a [String],
    /// The catalogue of the language to write in; `None` writes the source language.
    pub catalog: Option<&'a PoDocument>,
}

/// The whole of `dialogue` as a script.
#[must_use]
pub fn script(dialogue: &CompiledDialogue, sources: ScriptSources<'_>) -> Script {
    Builder::new(dialogue, sources).script()
}

impl Script {
    /// Only the blocks a conversation starting at any of `starts` can reach, in script order.
    #[must_use]
    pub fn reachable_from<'a>(&self, starts: impl IntoIterator<Item = &'a str>) -> Self {
        let index = self
            .blocks
            .iter()
            .enumerate()
            .map(|(position, block)| (block.id.as_str(), position))
            .collect::<BTreeMap<_, _>>();
        let mut reached = BTreeSet::new();
        let mut pending = starts
            .into_iter()
            .filter_map(|id| index.get(id).copied())
            .collect::<Vec<_>>();
        while let Some(position) = pending.pop() {
            if !reached.insert(position) {
                continue;
            }
            let mut targets = Vec::new();
            jump_targets(&self.blocks[position].entries, &mut targets);
            pending.extend(targets.iter().filter_map(|id| index.get(id).copied()));
        }
        Self {
            blocks: reached
                .into_iter()
                .map(|position| self.blocks[position].clone())
                .collect(),
        }
    }

    /// Only the blocks named in `ids`, in script order.
    #[must_use]
    pub fn only<'a>(&self, ids: impl IntoIterator<Item = &'a str>) -> Self {
        let ids = ids.into_iter().collect::<BTreeSet<_>>();
        Self {
            blocks: self
                .blocks
                .iter()
                .filter(|block| ids.contains(block.id.as_str()))
                .cloned()
                .collect(),
        }
    }
}

fn jump_targets<'a>(entries: &'a [ScriptEntry], targets: &mut Vec<&'a str>) {
    for entry in entries {
        match entry {
            ScriptEntry::Jump(ScriptTarget::Block(id)) => targets.push(id),
            ScriptEntry::Prompt { choices, .. } => {
                targets.extend(choices.iter().filter_map(|choice| match &choice.target {
                    ScriptTarget::Block(id) => Some(id.as_str()),
                    ScriptTarget::End => None,
                }));
            }
            ScriptEntry::If {
                then, otherwise, ..
            } => {
                jump_targets(then, targets);
                jump_targets(otherwise, targets);
            }
            ScriptEntry::Match { arms, .. } => {
                for arm in arms {
                    jump_targets(&arm.entries, targets);
                }
            }
            ScriptEntry::Line(_) | ScriptEntry::Effect { .. } | ScriptEntry::Jump(_) => {}
        }
    }
}
