//! The human script layout shared by `recite run` and `recite play --ui plain`: a label column
//! for speakers and event kinds, the words, and a right-hand column for IDs and results.
//!
//! Labels are speakers (plum capitals, as in Writer's margin) or event kinds (teal). On a terminal
//! the words wrap at word boundaries under their own column; anywhere else each row stays on one
//! line so the output greps and diffs cleanly.
use std::io::Write;

use unicode_width::UnicodeWidthStr;

use crate::error::CliError;
use crate::ink::Ink;
use crate::item_number::ItemNumber;

/// Wider terminals keep this measure so the right-hand column stays near the words.
const MAX_COLUMNS: usize = 100;
const LABEL_MIN: usize = 9;
const LABEL_MAX: usize = 14;
const GAP: usize = 2;
/// The narrowest column of words worth wrapping into.
const MIN_MEASURE: usize = 20;

pub(crate) struct Row {
    pub(crate) label: Label,
    pub(crate) text: String,
    pub(crate) trailing: String,
}

pub(crate) enum Label {
    Kind(String),
    Speaker(String),
    Unspoken,
    Choice {
        number: ItemNumber,
        selected: bool,
        available: bool,
    },
}

impl Row {
    pub(crate) fn kind(label: String, text: &str, trailing: String) -> Self {
        Self {
            label: Label::Kind(label),
            text: text.to_owned(),
            trailing,
        }
    }

    pub(crate) fn line(speaker: Option<&str>, text: &str, id: &str) -> Self {
        Self {
            label: speaker.map_or(Label::Unspoken, |speaker| {
                Label::Speaker(speaker.to_uppercase())
            }),
            text: text.to_owned(),
            trailing: id.to_owned(),
        }
    }
}

/// Leaves a speaker's name off the later rows of an unbroken run of their lines, so a run reads as
/// one speech.
#[derive(Debug, Default)]
pub(crate) struct SpeakerRun(Option<String>);

impl SpeakerRun {
    pub(crate) fn place(&mut self, mut row: Row) -> Row {
        match &row.label {
            Label::Speaker(name) if self.0.as_ref() == Some(name) => row.label = Label::Unspoken,
            Label::Speaker(name) => self.0 = Some(name.clone()),
            _ => self.0 = None,
        }
        row
    }
}

pub(crate) struct Layout {
    label_width: usize,
    columns: Option<usize>,
}

impl Layout {
    /// `label_width` is that of the widest label to fit, clamped to a usable column; `columns` is the terminal
    /// width, or `None` to keep each row on one line.
    pub(crate) fn new(label_width: usize, columns: Option<usize>) -> Self {
        Self {
            label_width: label_width.clamp(LABEL_MIN, LABEL_MAX),
            columns: columns.map(|columns| columns.min(MAX_COLUMNS)),
        }
    }

    /// A question in the words column, ending in a plum caret and left open for the answer.
    pub(crate) fn write_question<W: Write + ?Sized>(
        &self,
        writer: &mut W,
        ink: Ink,
        label: &Label,
        question: &str,
    ) -> Result<(), CliError> {
        let (label_text, label) = self.label(ink, label);
        let pad = " ".repeat(self.label_width.saturating_sub(label_text.width()) + GAP);
        write!(writer, "{label}{pad}{question} {} ", ink.plum(">"))?;
        writer.flush()?;
        Ok(())
    }

    pub(crate) fn write<W: Write + ?Sized>(
        &self,
        writer: &mut W,
        ink: Ink,
        row: &Row,
    ) -> Result<(), CliError> {
        let (label_text, label) = self.label(ink, &row.label);
        let pad = " ".repeat(self.label_width.saturating_sub(label_text.width()) + GAP);
        let indent = " ".repeat(self.label_width + GAP);
        // An event row's right-hand column is its result; every other row's is an ID.
        let trailing = match (&row.label, row.trailing.is_empty()) {
            (_, true) => String::new(),
            (Label::Kind(_), false) => ink.mint(&row.trailing),
            (_, false) => ink.navy(&row.trailing),
        };
        let Some(columns) = self.columns else {
            let separator = if row.trailing.is_empty() { "" } else { "  " };
            let line = format!("{label}{pad}{}{separator}{trailing}", row.text);
            writeln!(writer, "{}", line.trim_end())?;
            return Ok(());
        };
        // Each row keeps the terminal's width for its words and sets its own ID or result at the
        // right edge; one too wide to leave a usable measure follows its words instead.
        let room = columns.saturating_sub(self.label_width + GAP);
        if !row.trailing.is_empty() && room.saturating_sub(row.trailing.width() + GAP) < MIN_MEASURE
        {
            let joined = Row {
                label: Label::Kind(label_text),
                text: format!("{} · {}", row.text, row.trailing),
                trailing: String::new(),
            };
            return self.write(writer, ink, &joined);
        }
        let trailing_width = row.trailing.width();
        let measure = if row.trailing.is_empty() {
            room
        } else {
            room.saturating_sub(trailing_width + GAP)
        }
        .max(MIN_MEASURE);
        let wrapped = if row.text.is_empty() {
            vec![std::borrow::Cow::Borrowed("")]
        } else {
            textwrap::wrap(
                &row.text,
                textwrap::Options::new(measure).break_words(false),
            )
        };
        // A token too long for the measure (a call with long arguments) keeps its row whole; the
        // result then gets a right-aligned line of its own rather than breaking mid-word.
        if !row.trailing.is_empty() && wrapped.iter().any(|text| text.width() > measure) {
            for (index, text) in wrapped.iter().enumerate() {
                let lead = if index == 0 {
                    format!("{label}{pad}")
                } else {
                    indent.clone()
                };
                writeln!(writer, "{lead}{text}")?;
            }
            let fill = columns.saturating_sub(trailing_width);
            writeln!(writer, "{}{trailing}", " ".repeat(fill))?;
            return Ok(());
        }
        for (index, text) in wrapped.iter().enumerate() {
            if index == 0 {
                let fill = if row.trailing.is_empty() {
                    0
                } else {
                    measure.saturating_sub(text.width()) + GAP
                };
                let line = format!("{label}{pad}{text}{}{trailing}", " ".repeat(fill));
                writeln!(writer, "{}", line.trim_end())?;
            } else {
                writeln!(writer, "{indent}{text}")?;
            }
        }
        Ok(())
    }

    /// The label's plain text, for measuring, and its inked form.
    fn label(&self, ink: Ink, label: &Label) -> (String, String) {
        match label {
            Label::Kind(text) => (text.clone(), ink.teal(text)),
            Label::Speaker(text) => {
                let text = truncate(text, self.label_width);
                (text.clone(), ink.plum(&text))
            }
            Label::Unspoken => (String::new(), String::new()),
            Label::Choice {
                number,
                selected,
                available,
            } => {
                let marker = if *selected { ">" } else { " " };
                let text = format!("{marker} {number:>2}");
                let text = format!("{text:>width$}", width = self.label_width);
                // Every number that can be typed takes the plum; an unavailable one stays plain.
                let inked = if *available {
                    ink.plum(&text)
                } else {
                    text.clone()
                };
                (text, inked)
            }
        }
    }
}

fn truncate(text: &str, width: usize) -> String {
    if text.width() <= width {
        return text.to_owned();
    }
    let mut kept = String::new();
    for character in text.chars() {
        if kept.width() + 2 > width {
            break;
        }
        kept.push(character);
    }
    kept.push('…');
    kept
}
