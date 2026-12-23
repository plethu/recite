//! The human `recite run` transcript: structured entries collected during a fixture run, laid
//! out in the shared script layout. Choices list every option with the fixture's pick marked.
//! `recite trace` remains the machine-readable record.
use std::io::Write;

use unicode_width::UnicodeWidthStr;

use crate::error::CliError;
use crate::i18n::{Messages, MsgId};
use crate::ink::Ink;
use crate::item_number::ItemNumber;
use crate::script_layout::{Label, Layout, Row, SpeakerRun};

#[derive(Debug, Default)]
pub(crate) struct RunTranscript {
    entries: Vec<RunEntry>,
}

#[derive(Debug)]
enum RunEntry {
    Effect {
        id: String,
        call: String,
        mode: String,
        acknowledged: bool,
    },
    Condition {
        query: String,
        result: String,
    },
    Line(RunLine),
    Prompt {
        line: Option<RunLine>,
        choices: Vec<RunChoice>,
        selected: Option<String>,
    },
    End {
        deferred: Vec<String>,
    },
}

#[derive(Debug)]
pub(crate) struct RunLine {
    pub(crate) id: String,
    pub(crate) speaker: Option<String>,
    pub(crate) text: String,
}

#[derive(Debug)]
pub(crate) struct RunChoice {
    pub(crate) id: String,
    pub(crate) text: String,
    pub(crate) available: bool,
}

impl RunTranscript {
    pub(crate) fn effect(&mut self, id: String, call: String, mode: String) {
        self.entries.push(RunEntry::Effect {
            id,
            call,
            mode,
            acknowledged: false,
        });
    }

    /// Marks the most recent request with this ID; acknowledgements follow their request.
    pub(crate) fn acknowledge(&mut self, effect_id: &str) {
        let pending = self.entries.iter_mut().rev().find_map(|entry| match entry {
            RunEntry::Effect {
                id, acknowledged, ..
            } if id == effect_id => Some(acknowledged),
            _ => None,
        });
        if let Some(acknowledged) = pending {
            *acknowledged = true;
        }
    }

    pub(crate) fn condition(&mut self, query: String, result: String) {
        self.entries.push(RunEntry::Condition { query, result });
    }

    pub(crate) fn line(&mut self, line: RunLine) {
        self.entries.push(RunEntry::Line(line));
    }

    pub(crate) fn prompt(&mut self, line: Option<RunLine>, choices: Vec<RunChoice>) {
        self.entries.push(RunEntry::Prompt {
            line,
            choices,
            selected: None,
        });
    }

    /// Records the fixture's pick against the latest prompt that offered it.
    pub(crate) fn select(&mut self, choice_id: &str) {
        let prompt = self.entries.iter_mut().rev().find_map(|entry| match entry {
            RunEntry::Prompt {
                choices, selected, ..
            } if choices.iter().any(|choice| choice.id == choice_id) => Some(selected),
            _ => None,
        });
        if let Some(selected) = prompt {
            *selected = Some(choice_id.to_owned());
        }
    }

    pub(crate) fn end(&mut self, deferred: Vec<String>) {
        self.entries.push(RunEntry::End { deferred });
    }

    /// `columns` is the terminal width, or `None` to keep each entry on one line.
    pub(crate) fn write(
        &self,
        writer: &mut dyn Write,
        messages: &Messages,
        ink: Ink,
        columns: Option<usize>,
    ) -> Result<(), CliError> {
        let mut speakers = SpeakerRun::default();
        let rows: Vec<Row> = self
            .entries
            .iter()
            .flat_map(|entry| self.rows(entry, messages))
            .map(|row| speakers.place(row))
            .collect();
        let layout = Layout::new(self.label_width(messages), columns);
        for row in &rows {
            layout.write(writer, ink, row)?;
        }
        Ok(())
    }

    fn label_width(&self, messages: &Messages) -> usize {
        let kinds = [
            MsgId::RunLabelEffect,
            MsgId::RunLabelCondition,
            MsgId::RunLabelChoose,
            MsgId::RunLabelEnd,
            MsgId::RunLabelDeferred,
        ]
        .map(|id| messages.text(id).width());
        let speakers = self.entries.iter().filter_map(|entry| match entry {
            RunEntry::Line(line) => line.speaker.as_deref().map(str::width),
            RunEntry::Prompt { line, .. } => line
                .as_ref()
                .and_then(|line| line.speaker.as_deref())
                .map(str::width),
            _ => None,
        });
        kinds.into_iter().chain(speakers).max().unwrap_or_default()
    }

    fn rows(&self, entry: &RunEntry, messages: &Messages) -> Vec<Row> {
        match entry {
            RunEntry::Effect {
                call,
                mode,
                acknowledged,
                ..
            } => {
                let trailing = if *acknowledged {
                    messages.format(MsgId::RunEffectAcknowledged, [("mode", mode.as_str())])
                } else {
                    messages.format(MsgId::RunEffectMode, [("mode", mode.as_str())])
                };
                vec![Row::kind(
                    messages.text(MsgId::RunLabelEffect),
                    call,
                    trailing,
                )]
            }
            RunEntry::Condition { query, result } => vec![Row::kind(
                messages.text(MsgId::RunLabelCondition),
                query,
                result.clone(),
            )],
            RunEntry::Line(line) => vec![Row::line(line.speaker.as_deref(), &line.text, &line.id)],
            RunEntry::Prompt {
                line,
                choices,
                selected,
            } => {
                let mut rows = match line {
                    Some(line) => vec![Row::line(line.speaker.as_deref(), &line.text, &line.id)],
                    None => vec![Row::kind(
                        messages.text(MsgId::RunLabelChoose),
                        "",
                        String::new(),
                    )],
                };
                for (index, choice) in choices.iter().enumerate() {
                    let is_selected = selected.as_deref() == Some(choice.id.as_str());
                    let mut text = choice.text.clone();
                    if !choice.available {
                        text = format!("{text} ({})", messages.text(MsgId::RunChoiceUnavailable));
                    }
                    rows.push(Row {
                        label: Label::Choice {
                            number: ItemNumber::of_index(index),
                            selected: is_selected,
                            available: choice.available,
                        },
                        text,
                        trailing: choice.id.clone(),
                    });
                }
                rows
            }
            RunEntry::End { deferred } => {
                let mut rows = vec![Row::kind(
                    messages.text(MsgId::RunLabelEnd),
                    &messages.text(MsgId::RunEndText),
                    String::new(),
                )];
                rows.extend(deferred.iter().map(|call| {
                    Row::kind(messages.text(MsgId::RunLabelDeferred), call, String::new())
                }));
                rows
            }
        }
    }
}

#[cfg(test)]
mod tests;
