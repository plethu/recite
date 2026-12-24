//! A script built from a compiled asset.

use std::collections::BTreeMap;

use recite_core::compiled::{
    CompiledDialogue, CompiledDivertTarget, CompiledMatchPattern, CompiledStatementKind,
    MetadataRange, SourceMapIndex, SpeakerIndex, StatementRange,
};
use recite_core::decode_interpolation_text;

use super::super::recording::metadata_text;
use super::conditions::{call_text, expression_text};
use super::translations::{Translation, translations};
use super::{
    Script, ScriptArm, ScriptBlock, ScriptChoice, ScriptEntry, ScriptLine, ScriptLocation,
    ScriptSources, ScriptSpeaker, ScriptTarget, Wording, WordingLanguage,
};

pub(super) struct Builder<'a> {
    dialogue: &'a CompiledDialogue,
    sources: ScriptSources<'a>,
    translations: BTreeMap<&'a str, Translation<'a>>,
}

impl<'a> Builder<'a> {
    pub(super) fn new(dialogue: &'a CompiledDialogue, sources: ScriptSources<'a>) -> Self {
        Self {
            dialogue,
            sources,
            translations: sources.catalog.map(translations).unwrap_or_default(),
        }
    }

    pub(super) fn script(&self) -> Script {
        Script {
            blocks: self
                .dialogue
                .blocks
                .iter()
                .map(|block| ScriptBlock {
                    id: block.id.to_string(),
                    location: self.location(block.source_map),
                    entries: self.entries(block.statements, block.default_speaker),
                })
                .collect(),
        }
    }

    fn entries(
        &self,
        range: StatementRange,
        default_speaker: Option<SpeakerIndex>,
    ) -> Vec<ScriptEntry> {
        let start = range.start.as_u32() as usize;
        self.dialogue.statements[start..start + range.len as usize]
            .iter()
            .map(|statement| match &statement.kind {
                CompiledStatementKind::Line(line) => {
                    ScriptEntry::Line(self.line(line.as_u32() as usize, default_speaker))
                }
                CompiledStatementKind::Prompt { line, choices } => {
                    let first = choices.start.as_u32() as usize;
                    ScriptEntry::Prompt {
                        line: line.map(|line| self.line(line.as_u32() as usize, default_speaker)),
                        choices: (first..first + choices.len as usize)
                            .map(|index| self.choice(index))
                            .collect(),
                    }
                }
                CompiledStatementKind::Divert(target) => ScriptEntry::Jump(self.target(target)),
                CompiledStatementKind::End => ScriptEntry::Jump(ScriptTarget::End),
                CompiledStatementKind::If {
                    condition,
                    then_statements,
                    else_statements,
                } => ScriptEntry::If {
                    condition: expression_text(condition),
                    then: self.entries(*then_statements, default_speaker),
                    otherwise: self.entries(*else_statements, default_speaker),
                },
                CompiledStatementKind::Match { scrutinee, arms } => {
                    let first = arms.start.as_u32() as usize;
                    ScriptEntry::Match {
                        condition: call_text(&scrutinee.function, &scrutinee.args),
                        arms: self.dialogue.match_arms[first..first + arms.len as usize]
                            .iter()
                            .map(|arm| ScriptArm {
                                case: match &arm.pattern {
                                    CompiledMatchPattern::Variant(case) => Some(case.clone()),
                                    CompiledMatchPattern::Wildcard => None,
                                },
                                entries: self.entries(arm.statements, default_speaker),
                            })
                            .collect(),
                    }
                }
                CompiledStatementKind::Effect(effect) => {
                    let effect = &self.dialogue.effects[effect.as_u32() as usize];
                    ScriptEntry::Effect {
                        call: call_text(&effect.function, &effect.args),
                        mode: effect.mode,
                    }
                }
            })
            .collect()
    }

    fn line(&self, index: usize, default_speaker: Option<SpeakerIndex>) -> ScriptLine {
        let line = &self.dialogue.lines[index];
        let speaker = line.speaker.or(default_speaker).map(|speaker| {
            let id = self.dialogue.speakers[speaker.as_u32() as usize]
                .id
                .to_string();
            let name = self
                .sources
                .schema
                .and_then(|schema| schema.speakers.get(&id))
                .and_then(|definition| definition.display_name.clone());
            ScriptSpeaker { id, name }
        });
        let source =
            std::iter::once(line.source_text.as_str()).chain(line.plural_source_text.as_deref());
        let written = std::iter::once(line.authored_source_text.as_str())
            .chain(line.authored_plural_source_text.as_deref());
        ScriptLine {
            id: line.id.to_string(),
            speaker,
            wording: self.wording(line.id.as_str(), source, written),
            direction: self.direction(line.metadata),
            location: self.location(line.source_map),
        }
    }

    fn choice(&self, index: usize) -> ScriptChoice {
        let choice = &self.dialogue.choices[index];
        ScriptChoice {
            id: choice.id.to_string(),
            wording: self.wording(
                choice.id.as_str(),
                [choice.source_text.as_str()],
                [choice.authored_source_text.as_str()],
            ),
            requires: choice
                .availability_requirement
                .as_ref()
                .map(expression_text),
            target: self.target(&choice.target),
            location: self.location(choice.source_map),
        }
    }

    fn target(&self, target: &CompiledDivertTarget) -> ScriptTarget {
        match target {
            CompiledDivertTarget::Block(block) => {
                ScriptTarget::Block(self.dialogue.blocks[block.as_u32() as usize].id.to_string())
            }
            CompiledDivertTarget::End => ScriptTarget::End,
        }
    }

    /// `written` is `source` with its escapes, as catalogues hold it.
    fn wording<'t>(
        &self,
        id: &str,
        source: impl IntoIterator<Item = &'t str>,
        written: impl IntoIterator<Item = &'t str>,
    ) -> Wording {
        let owned = || source.into_iter().map(str::to_owned).collect();
        if self.sources.catalog.is_none() {
            return Wording {
                forms: owned(),
                language: WordingLanguage::Source,
            };
        }
        match self
            .translations
            .get(id)
            .filter(|translation| translation.source.iter().copied().eq(written))
        {
            Some(translation) => Wording {
                forms: translation
                    .forms
                    .iter()
                    .map(|form| decode_interpolation_text(form))
                    .collect(),
                language: WordingLanguage::Translated,
            },
            None => Wording {
                forms: owned(),
                language: WordingLanguage::Untranslated,
            },
        }
    }

    fn direction(&self, range: MetadataRange) -> Vec<(String, String)> {
        let metadata =
            &self.dialogue.metadata[range.start.as_u32() as usize..][..range.len as usize];
        self.sources
            .direction_keys
            .iter()
            .filter_map(|key| {
                let entry = metadata.iter().find(|entry| &entry.key == key)?;
                Some((key.clone(), metadata_text(&entry.value)))
            })
            .collect()
    }

    fn location(&self, index: SourceMapIndex) -> ScriptLocation {
        let span = &self.dialogue.source_maps[index.as_u32() as usize].span;
        ScriptLocation {
            file: span.file.clone(),
            line: span.start.line(),
        }
    }
}
