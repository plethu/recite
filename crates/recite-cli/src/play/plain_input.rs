use std::io::{Read, Write};

use recite_runtime::{
    ConditionExpectedType, ConditionValue,
    preview::{ConditionAnswer, PreviewConditionRequest},
};

use crate::error::CliError;
use crate::i18n::MsgId;

use super::plain_ui::PlainPlayUi;
use crate::script_layout::Label;

impl<R: Read + ?Sized, W: Write + ?Sized> PlainPlayUi<'_, R, W> {
    pub(super) fn read_condition(
        &mut self,
        request: &PreviewConditionRequest,
    ) -> Result<ConditionAnswer, CliError> {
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
                let value = read_line(self.input, "condition enum answer")?
                    .trim()
                    .to_owned();
                self.answered()?;
                if value.is_empty() {
                    self.invalid_input(self.messages.text(MsgId::PlayErrorEnterEnumVariant))?;
                    continue;
                }
                return Ok(ConditionAnswer::Value(ConditionValue::EnumVariant(value)));
            },
            ConditionExpectedType::Bool => loop {
                let question = self
                    .messages
                    .format(MsgId::PlayConditionPrompt, [("query", query.clone())]);
                self.question(&label, &question)?;
                let answer = read_line(self.input, "condition answer")?;
                self.answered()?;
                match answer.trim().to_ascii_lowercase().as_str() {
                    "y" | "yes" | "true" | "1" => return Ok(bool_answer(true)),
                    "n" | "no" | "false" | "0" => return Ok(bool_answer(false)),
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

fn bool_answer(value: bool) -> ConditionAnswer {
    ConditionAnswer::Value(ConditionValue::Bool(value))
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
