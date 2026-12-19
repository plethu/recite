//! A script laid out as rows to print, with its cues worded in the reader's language. Markdown,
//! HTML and PDF each draw these rows, so the three read alike.

use std::collections::BTreeSet;
use std::mem;

use recite_compiler::authoring::{
    ScriptChoice, ScriptEntry, ScriptLine, ScriptTarget, Wording, WordingLanguage,
};

use crate::i18n::{Messages, MsgId};

/// The widest the ID column grows, in characters; a longer ID takes its room from its own row.
pub(super) const ID_COLUMN_CHARS: usize = 16;

use super::super::script_project::ProjectScript;

pub(super) struct Document {
    pub(super) title: String,
    /// A line naming the language, when it isn't the source.
    pub(super) language: Option<String>,
    pub(super) languages: Languages,
    pub(super) rows: Vec<Row>,
}

impl Document {
    /// Whether every piece of text has a known language, which tagged formats can then declare.
    pub(super) fn languages_known(&self) -> bool {
        self.languages.words.is_some()
            && (self.languages.source.is_some()
                || !self.rows.iter().any(|row| {
                    matches!(
                        row,
                        Row::Line {
                            untranslated: Some(_),
                            ..
                        } | Row::Choice {
                            untranslated: Some(_),
                            ..
                        }
                    )
                }))
    }
}

/// The languages a script's text is in, as BCP 47 tags.
pub(super) struct Languages {
    /// The words': the translation's, or the source's when the project names it.
    pub(super) words: Option<String>,
    /// The source's, which untranslated words keep.
    pub(super) source: Option<String>,
    /// The cues', notes' and labels', from Recite's interface text.
    pub(super) interface: String,
}

impl Languages {
    /// The language of a row's words, `None` when it isn't known.
    pub(super) fn of_words(&self, untranslated: bool) -> Option<&str> {
        if untranslated {
            self.source.as_deref()
        } else {
            self.words.as_deref()
        }
    }
}

pub(super) enum Row {
    Block {
        id: String,
        location: String,
    },
    Line {
        depth: usize,
        voice: Voice,
        /// The line's direction values, such as a tone or a volume.
        direction: Option<String>,
        text: String,
        /// Set when the text stands in for a missing translation.
        untranslated: Option<String>,
        id: String,
    },
    Cue {
        depth: usize,
        text: String,
    },
    Jump {
        depth: usize,
        target: Target,
    },
    Choice {
        depth: usize,
        number: usize,
        text: String,
        untranslated: Option<String>,
        /// The conditions that offer the choice.
        requires: Option<String>,
        target: Target,
        id: String,
    },
}

impl Row {
    /// How many branches the row sits inside.
    pub(super) fn depth(&self) -> usize {
        match self {
            Self::Block { .. } => 0,
            Self::Line { depth, .. }
            | Self::Cue { depth, .. }
            | Self::Jump { depth, .. }
            | Self::Choice { depth, .. } => *depth,
        }
    }

    /// Whether the row adds to the choices just before it rather than starting a list.
    pub(super) fn continues_list(&self) -> bool {
        matches!(self, Self::Choice { number, .. } if *number > 1)
    }
}

/// Who speaks a line.
pub(super) enum Voice {
    Speaker(String),
    /// The same speaker as the line before, in one speech, which prints the name only where a
    /// page breaks the speech.
    Continuing(String),
    /// No one: narration or other unspoken text.
    Unspoken,
}

pub(super) enum Target {
    Block(String),
    /// A block this script leaves out, so nothing to link to.
    Omitted(String),
    End(String),
}

impl Target {
    pub(super) fn label(&self) -> &str {
        match self {
            Self::Block(id) | Self::Omitted(id) | Self::End(id) => id,
        }
    }
}

pub(super) fn document(project: &ProjectScript, messages: &Messages) -> Document {
    let mut rows = Vec::new();
    for block in &project.script.blocks {
        rows.push(Row::Block {
            id: block.id.clone(),
            location: format!("{}:{}", block.location.file, block.location.line),
        });
        entries(&block.entries, 0, messages, &mut rows);
    }
    merge_speeches(&mut rows);
    omit_missing_targets(&mut rows);
    let source = project.source_language.as_deref().map(language_tag);
    Document {
        title: project.title.clone(),
        language: project
            .locale
            .as_ref()
            .map(|locale| messages.format(MsgId::CliScriptLanguage, [("locale", locale.clone())])),
        languages: Languages {
            words: project
                .locale
                .as_deref()
                .map(language_tag)
                .or_else(|| source.clone()),
            source,
            interface: messages.locale().to_owned(),
        },
        rows,
    }
}

fn entries(entries: &[ScriptEntry], depth: usize, messages: &Messages, rows: &mut Vec<Row>) {
    for entry in entries {
        match entry {
            ScriptEntry::Line(line) => rows.push(line_row(line, depth, messages)),
            ScriptEntry::Prompt { line, choices } => {
                if let Some(line) = line {
                    rows.push(line_row(line, depth, messages));
                }
                for (index, choice) in choices.iter().enumerate() {
                    rows.push(choice_row(choice, index + 1, depth, messages));
                }
            }
            ScriptEntry::If {
                condition,
                then,
                otherwise,
            } => {
                cue(
                    rows,
                    depth,
                    messages.format(MsgId::CliScriptIf, [("condition", condition.clone())]),
                );
                self::entries(then, depth + 1, messages, rows);
                if !otherwise.is_empty() {
                    cue(rows, depth, messages.text(MsgId::CliScriptOtherwise));
                    self::entries(otherwise, depth + 1, messages, rows);
                }
            }
            ScriptEntry::Match { condition, arms } => {
                for arm in arms {
                    let text = match &arm.case {
                        Some(case) => messages.format(
                            MsgId::CliScriptCase,
                            [("condition", condition.clone()), ("case", case.clone())],
                        ),
                        None => messages.format(
                            MsgId::CliScriptCaseOther,
                            [("condition", condition.clone())],
                        ),
                    };
                    cue(rows, depth, text);
                    self::entries(&arm.entries, depth + 1, messages, rows);
                }
            }
            ScriptEntry::Effect { call, mode } => cue(
                rows,
                depth,
                messages.format(
                    MsgId::CliScriptEffect,
                    [("mode", mode.as_str().to_owned()), ("call", call.clone())],
                ),
            ),
            ScriptEntry::Jump(target) => rows.push(Row::Jump {
                depth,
                target: self::target(target, messages),
            }),
        }
    }
}

fn cue(rows: &mut Vec<Row>, depth: usize, text: String) {
    rows.push(Row::Cue { depth, text });
}

fn line_row(line: &ScriptLine, depth: usize, messages: &Messages) -> Row {
    let direction = line
        .direction
        .iter()
        .map(|(_, value)| value.as_str())
        .collect::<Vec<_>>();
    Row::Line {
        depth,
        voice: line.speaker.as_ref().map_or(Voice::Unspoken, |speaker| {
            Voice::Speaker(speaker.label().to_owned())
        }),
        direction: (!direction.is_empty()).then(|| direction.join(", ")),
        text: text(&line.wording),
        untranslated: untranslated(&line.wording, messages),
        id: line.id.clone(),
    }
}

fn choice_row(choice: &ScriptChoice, number: usize, depth: usize, messages: &Messages) -> Row {
    let requires = choice
        .requires
        .iter()
        .map(|condition| {
            messages.format(MsgId::CliScriptRequires, [("condition", condition.clone())])
        })
        .collect::<Vec<_>>();
    Row::Choice {
        depth,
        number,
        text: text(&choice.wording),
        untranslated: untranslated(&choice.wording, messages),
        requires: (!requires.is_empty()).then(|| requires.join("; ")),
        target: target(&choice.target, messages),
        id: choice.id.clone(),
    }
}

fn target(target: &ScriptTarget, messages: &Messages) -> Target {
    match target {
        ScriptTarget::Block(id) => Target::Block(id.clone()),
        ScriptTarget::End => Target::End(messages.text(MsgId::CliScriptEnd)),
    }
}

fn omit_missing_targets(rows: &mut [Row]) {
    let blocks = rows
        .iter()
        .filter_map(|row| match row {
            Row::Block { id, .. } => Some(id.clone()),
            _ => None,
        })
        .collect::<BTreeSet<_>>();
    for row in rows {
        if let Row::Jump { target, .. } | Row::Choice { target, .. } = row
            && let Target::Block(id) = target
            && !blocks.contains(id)
        {
            *target = Target::Omitted(mem::take(id));
        }
    }
}

/// Leaves a speaker's name off the later lines of an unbroken run of their lines, so a run reads
/// as one speech. A line keeps its direction, which may change within a speech.
fn merge_speeches(rows: &mut [Row]) {
    let mut speaking = None::<(usize, String)>;
    for row in rows {
        let Row::Line {
            depth,
            voice,
            direction,
            ..
        } = row
        else {
            speaking = None;
            continue;
        };
        let Voice::Speaker(name) = voice else {
            speaking = None;
            continue;
        };
        let name = name.clone();
        let continues = speaking
            .as_ref()
            .is_some_and(|(at, previous)| at == depth && *previous == name && direction.is_none());
        if continues {
            *voice = Voice::Continuing(name.clone());
        }
        speaking = Some((*depth, name));
    }
}

/// A gettext locale such as `pt_BR` as the BCP 47 tag `pt-BR`.
fn language_tag(locale: &str) -> String {
    locale.replace('_', "-")
}

/// A plural line's forms, one after another.
fn text(wording: &Wording) -> String {
    wording.forms.join(" / ")
}

fn untranslated(wording: &Wording, messages: &Messages) -> Option<String> {
    (wording.language == WordingLanguage::Untranslated)
        .then(|| messages.text(MsgId::CliScriptUntranslated))
}
