use std::{
    collections::{BTreeMap, VecDeque},
    io,
};

use crossterm::event::{self, Event, KeyEventKind};
use ratatui::{
    Terminal,
    backend::{Backend, CrosstermBackend},
};
use recite_core::compiled::CompiledDialogue;

use crate::dialogue_locale::DialogueTraversalPreview;
use crate::error::CliError;
use crate::i18n::Messages;
use crate::tui::{PromptMode, TuiIntent, TuiSettings, enter_terminal, map_key, restore_terminal};

use super::record::{Recording, run_play};
use render::render_tui;
use state::{TuiState, TuiTranscriptEntry, TuiTranscriptKind};

mod choice;
mod interaction;
mod preview;
mod render;
mod state;

pub(super) fn run_tui_stdio(
    asset: &CompiledDialogue,
    block: &str,
    settings: TuiSettings,
    messages: &Messages,
    dialogue_preview: Option<DialogueTraversalPreview<'_>>,
    recording: Option<&mut Recording<'_>>,
) -> Result<(), CliError> {
    let mut restore_guard = enter_terminal()?;
    let stdout = io::stdout();
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;
    let mut ui = TuiPlayUi::new(&mut terminal, settings, messages, std::iter::empty());
    let result = run_play(asset, block, dialogue_preview, recording, &mut ui);
    let restore_result = restore_terminal(&mut terminal);
    if restore_result.is_ok() {
        restore_guard.disarm();
    }
    match (result, restore_result) {
        (Err(CliError::PlayInterrupted), Ok(())) => Ok(()),
        (result, Ok(())) => result,
        (_, Err(error)) => Err(error),
    }
}

struct TuiPlayUi<'a, B: Backend> {
    terminal: &'a mut Terminal<B>,
    state: TuiState,
    settings: TuiSettings,
    messages: &'a Messages,
    /// Remembers the last displayed boolean value for prompt ergonomics only.
    /// PreviewSession remains the sole condition/traversal authority.
    condition_values: BTreeMap<String, bool>,
    input_intents: VecDeque<TuiIntent>,
}

impl<'a, B: Backend<Error: Send + Sync + 'static>> TuiPlayUi<'a, B> {
    fn new(
        terminal: &'a mut Terminal<B>,
        settings: TuiSettings,
        messages: &'a Messages,
        intents: impl IntoIterator<Item = TuiIntent>,
    ) -> Self {
        let state = TuiState {
            key_hints: settings.key_hints,
            keymap: settings.keymap,
            palette: crate::tui::TuiPalette::from_settings(&settings),
            ..TuiState::default()
        };
        Self {
            terminal,
            state,
            settings,
            messages,
            condition_values: BTreeMap::new(),
            input_intents: intents.into_iter().collect(),
        }
    }

    fn push(
        &mut self,
        kind: TuiTranscriptKind,
        id: Option<String>,
        text: impl Into<String>,
    ) -> Result<(), CliError> {
        self.state.transcript.push(TuiTranscriptEntry {
            speaker: None,
            kind,
            id,
            text: text.into(),
        });
        self.render()
    }

    fn render(&mut self) -> Result<(), CliError> {
        let state = &self.state;
        let messages = self.messages;
        self.terminal
            .draw(|frame| render_tui(frame, state, messages))
            .map_err(io::Error::other)?;
        Ok(())
    }

    fn read_intent(&mut self, mode: PromptMode) -> Result<TuiIntent, CliError> {
        if let Some(intent) = self.input_intents.pop_front() {
            self.render()?;
            return Ok(intent);
        }
        loop {
            self.render()?;
            if let Event::Key(key) = event::read()? {
                if key.kind != KeyEventKind::Press {
                    continue;
                }
                return Ok(map_key(self.settings.keymap, mode, key));
            }
        }
    }
}

#[cfg(test)]
mod tests;
