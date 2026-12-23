use std::io::{Read, Write};

use recite_core::ChoiceId;
use recite_runtime::{DialogueChoice, preview::PreviewPrompt};

use crate::error::CliError;
use crate::i18n::{Messages, MsgId};
use crate::item_number::ItemNumber;

use super::choice_selection::ChoiceSelection;
use super::plain_input::read_line;
use super::plain_ui::PlainPlayUi;
use crate::script_layout::{Label, Row};

impl<R: Read + ?Sized, W: Write + ?Sized> PlainPlayUi<'_, R, W> {
    pub(super) fn read_choice(&mut self, prompt: &PreviewPrompt) -> Result<ChoiceId, CliError> {
        self.write_prompt(prompt)?;
        loop {
            self.write_choice_question(prompt)?;
            let input = read_line(self.input, "choice selection")?;
            self.answered()?;
            let selection = match ChoiceSelection::parse(input.trim(), self.messages) {
                Ok(selection) => selection,
                Err(CliError::PlayInvalidInput(message)) => {
                    self.invalid_input(message)?;
                    continue;
                }
                Err(error) => return Err(error),
            };
            match self.resolve_choice(selection, prompt) {
                Ok(choice) => return Ok(choice),
                Err(message) => self.invalid_input(message)?,
            }
        }
    }

    pub(super) fn write_prompt(&mut self, prompt: &PreviewPrompt) -> Result<(), CliError> {
        if let Some(line) = prompt.line() {
            self.write_line(line)?;
        }
        for (index, choice) in prompt.choices().iter().enumerate() {
            let text = match unavailable_note(self.messages, choice) {
                Some(note) => format!("{} {note}", choice.text),
                None => choice.text.clone(),
            };
            self.row(Row {
                label: Label::Choice {
                    number: ItemNumber::of_index(index),
                    selected: false,
                    available: choice.availability.is_available(),
                },
                text,
                trailing: choice.id.as_str().to_owned(),
            })?;
        }
        Ok(())
    }

    fn write_choice_question(&mut self, prompt: &PreviewPrompt) -> Result<(), CliError> {
        let label = self.kind_label(MsgId::RunLabelChoose);
        let question = self.messages.format(
            MsgId::PlayChoicePrompt,
            recite_ui::UiArgs::from([(
                "count".to_owned(),
                recite_ui::UiArg::from(prompt.choices().len()),
            )]),
        );
        self.question(&label, &question)
    }

    fn resolve_choice(
        &self,
        selection: ChoiceSelection,
        prompt: &PreviewPrompt,
    ) -> Result<ChoiceId, String> {
        match selection {
            ChoiceSelection::Index(index) => {
                let numeric_id = index.to_string();
                let choice = if let Some(choice) = prompt
                    .choices()
                    .iter()
                    .find(|choice| choice.id.as_str() == numeric_id)
                {
                    choice
                } else if index == 0 || index > prompt.choices().len() {
                    return Err(self.messages.format(
                        MsgId::PlayErrorChoiceIndexOutOfRange,
                        recite_ui::UiArgs::from([
                            ("index".to_owned(), recite_ui::UiArg::from(index)),
                            (
                                "count".to_owned(),
                                recite_ui::UiArg::from(prompt.choices().len()),
                            ),
                        ]),
                    ));
                } else {
                    &prompt.choices()[index - 1]
                };
                if choice.availability.is_available() {
                    Ok(choice.id.clone())
                } else {
                    Err(unavailable_choice_message(self.messages, choice))
                }
            }
            ChoiceSelection::Id(id) => {
                let choice_id = ChoiceId::new(id.clone()).map_err(|error| {
                    self.messages.format(
                        MsgId::PlayErrorChoiceIdInvalid,
                        [("id", id.clone()), ("error", error.to_string())],
                    )
                })?;
                let Some(choice) = prompt
                    .choices()
                    .iter()
                    .find(|choice| choice.id == choice_id)
                else {
                    return Err(self
                        .messages
                        .format(MsgId::PlayErrorChoiceIdUnavailable, [("id", id)]));
                };
                if choice.availability.is_available() {
                    Ok(choice_id)
                } else {
                    Err(unavailable_choice_message(self.messages, choice))
                }
            }
        }
    }
}

fn unavailable_note(messages: &Messages, choice: &DialogueChoice) -> Option<String> {
    if choice.availability.is_available() {
        return None;
    }
    Some(
        match choice
            .availability
            .primary_reason()
            .map(|reason| reason.source_text.as_str())
        {
            Some(reason) if !reason.is_empty() => messages.format(
                MsgId::PlayChoiceUnavailableReason,
                [("reason", reason.to_owned())],
            ),
            _ => messages.text(MsgId::PlayChoiceUnavailable),
        },
    )
}

fn unavailable_choice_message(messages: &Messages, choice: &DialogueChoice) -> String {
    match choice
        .availability
        .primary_reason()
        .map(|reason| reason.source_text.as_str())
    {
        Some(reason) if !reason.is_empty() => messages.format(
            MsgId::PlayErrorChoiceUnavailableReason,
            [
                ("id", choice.id.as_str().to_owned()),
                ("reason", reason.to_owned()),
            ],
        ),
        _ => messages.format(
            MsgId::PlayErrorChoiceUnavailable,
            [("id", choice.id.as_str().to_owned())],
        ),
    }
}
