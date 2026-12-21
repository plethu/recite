use std::io::{IsTerminal, Read, Write};

use recite_core::{ChoiceId, EffectId, compiled::CompiledDialogue};
use recite_runtime::{
    DialogueEffectRequest, DialogueLine,
    preview::{PreviewConditionRequest, PreviewConditionResult, PreviewPrompt},
};
use unicode_width::UnicodeWidthStr;

use crate::error::CliError;
use crate::i18n::{Messages, MsgId};
use crate::ink::Ink;
use crate::script_layout::{Label, Layout, Row, SpeakerRun};

use super::preview::{AtEnd, PreviewPlayUi};

/// How plain play meets its terminal. The default is a pipe: no colour, one row per line, and every
/// answer recorded in the output.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct PlainTerminal {
    pub(super) ink: Ink,
    pub(super) columns: Option<usize>,
    /// The terminal shows what the player types, so result rows would repeat the answer.
    pub(super) echoes_input: bool,
    /// Someone is typing, so END asks whether to play again; piped input just ends.
    pub(super) offers_restart: bool,
}

impl PlainTerminal {
    pub(super) fn detect() -> Self {
        let stdout = std::io::stdout().is_terminal();
        Self {
            ink: Ink::stdout(),
            columns: stdout
                .then(|| crossterm::terminal::size().ok())
                .flatten()
                .map(|(width, _)| usize::from(width)),
            echoes_input: stdout && std::io::stdin().is_terminal(),
            offers_restart: std::io::stdin().is_terminal(),
        }
    }
}

pub(super) struct PlainPlayUi<'a, R: ?Sized, W: ?Sized> {
    pub(super) input: &'a mut R,
    pub(super) output: &'a mut W,
    pub(super) messages: &'a Messages,
    pub(super) terminal: PlainTerminal,
    layout: Layout,
    speakers: SpeakerRun,
    /// A choice was just made; the next row starts a new paragraph.
    turn_ended: bool,
}

impl<'a, R: ?Sized, W: Write + ?Sized> PlainPlayUi<'a, R, W> {
    pub(super) fn new(
        input: &'a mut R,
        output: &'a mut W,
        messages: &'a Messages,
        asset: &CompiledDialogue,
        terminal: PlainTerminal,
    ) -> Self {
        let kinds = [
            MsgId::RunLabelEffect,
            MsgId::RunLabelCondition,
            MsgId::RunLabelChoose,
            MsgId::RunLabelEnd,
            MsgId::RunLabelDeferred,
        ]
        .map(|id| messages.text(id).width());
        let speakers = asset
            .speakers
            .iter()
            .map(|speaker| speaker.id.as_str().width());
        let label = kinds.into_iter().chain(speakers).max().unwrap_or_default();
        Self {
            input,
            output,
            messages,
            terminal,
            layout: Layout::new(label, terminal.columns),
            speakers: SpeakerRun::default(),
            turn_ended: false,
        }
    }

    pub(super) fn row(&mut self, row: Row) -> Result<(), CliError> {
        self.open_paragraph()?;
        let row = self.speakers.place(row);
        self.layout.write(self.output, self.terminal.ink, &row)
    }

    /// Asks in the words column and leaves the line open for the answer.
    pub(super) fn question(&mut self, label: &Label, question: &str) -> Result<(), CliError> {
        self.open_paragraph()?;
        self.speakers = SpeakerRun::default();
        self.layout
            .write_question(self.output, self.terminal.ink, label, question)
    }

    /// Ends the question's line when the terminal did not echo the answer's newline.
    pub(super) fn answered(&mut self) -> Result<(), CliError> {
        if !self.terminal.echoes_input {
            writeln!(self.output)?;
        }
        Ok(())
    }

    pub(super) fn end_turn(&mut self) {
        self.turn_ended = true;
    }

    pub(super) fn kind_label(&self, id: MsgId) -> Label {
        Label::Kind(self.messages.text(id))
    }

    pub(super) fn invalid_input(&mut self, message: String) -> Result<(), CliError> {
        let message = self
            .messages
            .format(MsgId::PlayInvalidInput, [("message", message)]);
        let row = Row {
            label: Label::Unspoken,
            text: self.terminal.ink.warning(message),
            trailing: String::new(),
        };
        self.row(row)
    }

    fn open_paragraph(&mut self) -> Result<(), CliError> {
        if std::mem::take(&mut self.turn_ended) {
            writeln!(self.output)?;
        }
        Ok(())
    }
}

impl<R: Read + ?Sized, W: Write + ?Sized> PreviewPlayUi for PlainPlayUi<'_, R, W> {
    fn messages(&self) -> &Messages {
        self.messages
    }

    fn start(&mut self, asset: &CompiledDialogue, block: &str) -> Result<(), CliError> {
        self.write_start(asset, block)
    }

    fn line(&mut self, line: &DialogueLine) -> Result<(), CliError> {
        self.write_line(line)
    }

    fn choice(&mut self, prompt: &PreviewPrompt) -> Result<ChoiceId, CliError> {
        self.read_choice(prompt)
    }

    fn replayed_choice(
        &mut self,
        prompt: &PreviewPrompt,
        choice_id: &ChoiceId,
    ) -> Result<(), CliError> {
        self.write_prompt(prompt)?;
        if self.terminal.echoes_input {
            self.write_choice(choice_id)?;
        }
        Ok(())
    }

    fn selected_choice(&mut self, choice_id: &ChoiceId) -> Result<(), CliError> {
        self.write_selected_choice(choice_id)
    }

    fn condition(
        &mut self,
        request: &PreviewConditionRequest,
    ) -> Result<PreviewConditionResult, CliError> {
        self.read_condition(request)
    }

    fn replayed_condition(
        &mut self,
        request: &PreviewConditionRequest,
        result: &PreviewConditionResult,
    ) -> Result<(), CliError> {
        if self.terminal.echoes_input {
            self.write_condition(request, result)?;
        }
        Ok(())
    }

    fn condition_result(
        &mut self,
        request: &PreviewConditionRequest,
        result: &PreviewConditionResult,
    ) -> Result<(), CliError> {
        self.write_condition_result(request, result)
    }

    fn effect(&mut self, effect: &DialogueEffectRequest) -> Result<(), CliError> {
        self.write_effect(effect)
    }

    fn acknowledge(&mut self, effect: &DialogueEffectRequest) -> Result<(), CliError> {
        self.read_acknowledgement(effect)
    }

    fn acknowledged(&mut self, _effect_id: &EffectId) -> Result<(), CliError> {
        Ok(())
    }

    fn invalid_input(&mut self, message: String) -> Result<(), CliError> {
        Self::invalid_input(self, message)
    }

    fn end(&mut self, deferred_effects: &[DialogueEffectRequest]) -> Result<AtEnd, CliError> {
        self.write_end(deferred_effects)?;
        self.read_restart()
    }

    fn restart(&mut self, asset: &CompiledDialogue, block: &str) -> Result<(), CliError> {
        writeln!(self.output)?;
        self.speakers = SpeakerRun::default();
        self.turn_ended = false;
        self.write_start(asset, block)
    }
}
