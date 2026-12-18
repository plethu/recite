use std::io::{Read, Write};

use recite_runtime::{
    ConditionExpectedType, ConditionValue,
    preview::{PreviewConditionRequest, PreviewConditionResult},
};

use crate::error::CliError;
use crate::i18n::MsgId;

use super::plain_ui::PlainPlayUi;
use super::preview::AtEnd;
use crate::script_layout::Label;

impl<R: Read + ?Sized, W: Write + ?Sized> PlainPlayUi<'_, R, W> {
    pub(super) fn read_condition(
        &mut self,
        request: &PreviewConditionRequest,
    ) -> Result<PreviewConditionResult, CliError> {
        let query = recite_fixture::condition_query(request);
        let label = self.kind_label(MsgId::RunLabelCondition);
        match request.query().expected_type() {
            ConditionExpectedType::Enum => loop {
                let variants = request
                    .query()
                    .enum_variants()
                    .collect::<Vec<_>>()
                    .join("/");
                let question = if variants.is_empty() {
                    self.messages
                        .format(MsgId::PlayEnumConditionPrompt, [("query", query.clone())])
                } else {
                    let message = if request.query().accepts_other_variants() {
                        MsgId::PlayEnumConditionOpenPrompt
                    } else {
                        MsgId::PlayEnumConditionVariantsPrompt
                    };
                    self.messages
                        .format(message, [("query", query.clone()), ("variants", variants)])
                };
                self.question(&label, &question)?;
                let value = read_line(self.input, "condition enum value")?
                    .trim()
                    .to_owned();
                self.answered()?;
                if value.is_empty() {
                    self.invalid_input(self.messages.text(MsgId::PlayErrorEnterEnumVariant))?;
                    continue;
                }
                return Ok(PreviewConditionResult::Value(ConditionValue::EnumVariant(
                    value,
                )));
            },
            ConditionExpectedType::Bool => loop {
                let question = self
                    .messages
                    .format(MsgId::PlayConditionPrompt, [("query", query.clone())]);
                self.question(&label, &question)?;
                let value = read_line(self.input, "condition value")?;
                self.answered()?;
                match value.trim().to_ascii_lowercase().as_str() {
                    "y" | "yes" | "true" | "1" => return Ok(bool_result(true)),
                    "n" | "no" | "false" | "0" => return Ok(bool_result(false)),
                    _ => self.invalid_input(self.messages.text(MsgId::PlayErrorEnterYOrN))?,
                }
            },
        }
    }

    pub(super) fn read_acknowledgement(
        &mut self,
        _effect: &recite_runtime::DialogueEffectRequest,
    ) -> Result<(), CliError> {
        loop {
            let question = self.messages.text(MsgId::PlayAckPrompt);
            self.question(&Label::Unspoken, &question)?;
            let input = read_line(self.input, "blocking effect acknowledgement")?;
            self.answered()?;
            if input.trim().is_empty() || input.trim().eq_ignore_ascii_case("ack") {
                return Ok(());
            }
            self.invalid_input(self.messages.text(MsgId::PlayErrorPressEnterOrAck))?;
        }
    }
}

impl<R: Read + ?Sized, W: Write + ?Sized> PlainPlayUi<'_, R, W> {
    /// Asks at END whether to play again, when someone is typing. Enter, `q` or the end of input
    /// quit.
    pub(super) fn read_restart(&mut self) -> Result<AtEnd, CliError> {
        if !self.terminal.offers_restart {
            return Ok(AtEnd::Quit);
        }
        loop {
            let question = self.messages.text(MsgId::PlayRestartPrompt);
            self.question(&Label::Unspoken, &question)?;
            let answer = match read_line(self.input, "restart answer") {
                Ok(answer) => answer,
                Err(CliError::PlayEof { .. }) => {
                    writeln!(self.output)?;
                    return Ok(AtEnd::Quit);
                }
                Err(error) => return Err(error),
            };
            self.answered()?;
            match answer.trim().to_ascii_lowercase().as_str() {
                "" | "q" => return Ok(AtEnd::Quit),
                "r" => return Ok(AtEnd::Restart),
                _ => self.invalid_input(self.messages.text(MsgId::PlayErrorRestartAnswer))?,
            }
        }
    }
}

fn bool_result(value: bool) -> PreviewConditionResult {
    PreviewConditionResult::Value(ConditionValue::Bool(value))
}

pub(super) fn read_line<R: Read + ?Sized>(
    input: &mut R,
    field: &'static str,
) -> Result<String, CliError> {
    let mut byte = [0_u8; 1];
    let mut line = Vec::new();
    loop {
        match input.read(&mut byte) {
            Ok(0) if line.is_empty() => return Err(CliError::PlayEof { field }),
            Ok(0) => break,
            Ok(_) if byte[0] == b'\n' => break,
            Ok(_) => line.push(byte[0]),
            Err(error) => return Err(CliError::Io(error)),
        }
    }
    Ok(String::from_utf8_lossy(&line).into_owned())
}
