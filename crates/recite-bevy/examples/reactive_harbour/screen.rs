use std::collections::VecDeque;

use recite_bevy::scrollback::DisplayedText;
use recite_core::LocaleId;
use recite_runtime::{DialogueChoice, DialogueEvent, DialogueLine};
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize)]
pub(super) struct Line {
    pub(super) id: String,
    pub(super) displayed: DisplayedText,
}

#[derive(Serialize, Deserialize)]
struct OptionRow {
    id: String,
    available: bool,
    displayed: DisplayedText,
}

#[derive(Serialize, Deserialize)]
enum Beat {
    Line(Line),
    Prompt(Vec<OptionRow>),
    End,
}

#[derive(Default, Serialize, Deserialize)]
pub(super) struct Screen {
    pub(super) locale: Option<String>,
    queue: VecDeque<Beat>,
    prompt: Vec<OptionRow>,
    ended: bool,
}

impl Screen {
    pub(super) fn enqueue(
        &mut self,
        events: Vec<DialogueEvent>,
        locale: Option<&LocaleId>,
        keeper_name: &str,
    ) {
        let line = |line: DialogueLine| {
            let mut displayed = DisplayedText::new(line.text, locale.cloned());
            displayed.speaker = line.speaker.map(|id| match id.as_str() {
                "keeper" => keeper_name.to_owned(),
                "ives" => "Ives".to_owned(),
                "narrator" => "Narrator".to_owned(),
                _ => id.to_string(),
            });
            Beat::Line(Line {
                id: line.id.to_string(),
                displayed,
            })
        };
        for event in events {
            match event {
                DialogueEvent::Line(value) => self.queue.push_back(line(value)),
                DialogueEvent::Prompt {
                    line: lead_in,
                    choices,
                } => {
                    self.queue.extend(lead_in.map(line));
                    self.queue.push_back(Beat::Prompt(rows(choices, locale)));
                }
                DialogueEvent::Effect(_) => {}
                DialogueEvent::End { .. } => self.queue.push_back(Beat::End),
            }
        }
    }

    pub(super) fn advance(&mut self) -> Option<Line> {
        match self.queue.pop_front() {
            Some(Beat::Line(line)) => {
                println!(
                    "{}: {}",
                    line.displayed.speaker.as_deref().unwrap_or(""),
                    line.displayed.text
                );
                Some(line)
            }
            Some(Beat::Prompt(options)) => {
                for row in &options {
                    let lock = if row.available { "" } else { " [locked]" };
                    println!("  {}{}", row.displayed.text, lock);
                }
                self.prompt = options;
                None
            }
            Some(Beat::End) => {
                self.ended = true;
                None
            }
            None => None,
        }
    }

    pub(super) fn response(&self, id: &str) -> Option<&DisplayedText> {
        assert!(self.queue.is_empty());
        self.prompt
            .iter()
            .find(|row| row.id == id)
            .map(|row| &row.displayed)
    }

    pub(super) fn row_available(&self, id: &str) -> Option<bool> {
        self.prompt
            .iter()
            .find(|row| row.id == id)
            .map(|row| row.available)
    }

    pub(super) fn clear_prompt(&mut self) {
        self.prompt.clear();
    }

    pub(super) fn ended(&self) -> bool {
        self.ended
    }
}

fn rows(choices: Vec<DialogueChoice>, locale: Option<&LocaleId>) -> Vec<OptionRow> {
    choices
        .into_iter()
        .map(|choice| OptionRow {
            id: choice.id.to_string(),
            available: choice.availability.is_available(),
            displayed: DisplayedText::new(choice.text, locale.cloned()),
        })
        .collect()
}
