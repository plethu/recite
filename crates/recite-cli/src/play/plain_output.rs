use std::io::Write;

use recite_core::{ChoiceId, compiled::CompiledDialogue};
use recite_runtime::{
    DialogueEffectRequest, DialogueLine,
    preview::{PreviewConditionRequest, PreviewConditionResult},
};

use crate::error::CliError;
use crate::i18n::MsgId;
use crate::runtime_format::effect_call;
use crate::script_layout::Row;

use super::plain_ui::PlainPlayUi;

impl<R: ?Sized, W: Write + ?Sized> PlainPlayUi<'_, R, W> {
    pub(super) fn write_start(
        &mut self,
        asset: &CompiledDialogue,
        block: &str,
    ) -> Result<(), CliError> {
        let title = self.messages.format(
            MsgId::PlayStart,
            [
                ("asset", asset.header.asset_id.as_str().to_owned()),
                ("block", block.to_owned()),
            ],
        );
        writeln!(self.output, "{}\n", self.terminal.ink.strong(title))?;
        Ok(())
    }

    pub(super) fn write_line(&mut self, line: &DialogueLine) -> Result<(), CliError> {
        self.row(Row::line(
            line.speaker.as_ref().map(|speaker| speaker.as_str()),
            &line.text,
            line.id.as_str(),
        ))
    }

    /// Recorded only where the terminal did not already show the answer.
    pub(super) fn write_selected_choice(&mut self, choice_id: &ChoiceId) -> Result<(), CliError> {
        if !self.terminal.echoes_input {
            self.write_choice(choice_id)?;
        }
        self.end_turn();
        Ok(())
    }

    pub(super) fn write_choice(&mut self, choice_id: &ChoiceId) -> Result<(), CliError> {
        let label = self.messages.text(MsgId::RunLabelChoose);
        self.row(Row::kind(label, choice_id.as_str(), String::new()))
    }

    pub(super) fn write_condition_result(
        &mut self,
        request: &PreviewConditionRequest,
        result: &PreviewConditionResult,
    ) -> Result<(), CliError> {
        if self.terminal.echoes_input {
            return Ok(());
        }
        self.write_condition(request, result)
    }

    pub(super) fn write_condition(
        &mut self,
        request: &PreviewConditionRequest,
        result: &PreviewConditionResult,
    ) -> Result<(), CliError> {
        let PreviewConditionResult::Value(value) = result else {
            return Ok(());
        };
        let result = match value {
            recite_runtime::ConditionValue::Bool(value) => value.to_string(),
            recite_runtime::ConditionValue::EnumVariant(value) => value.clone(),
        };
        let label = self.messages.text(MsgId::RunLabelCondition);
        let query = recite_fixture::condition_query(request);
        self.row(Row::kind(label, &query, result))
    }

    pub(super) fn write_effect(&mut self, effect: &DialogueEffectRequest) -> Result<(), CliError> {
        let label = self.messages.text(MsgId::RunLabelEffect);
        let call = effect_call(effect, self.messages);
        let mode = self
            .messages
            .format(MsgId::RunEffectMode, [("mode", effect.mode.to_string())]);
        self.row(Row::kind(label, &call, mode))
    }

    pub(super) fn write_end(
        &mut self,
        deferred_effects: &[DialogueEffectRequest],
    ) -> Result<(), CliError> {
        let end = self.messages.text(MsgId::RunLabelEnd);
        let text = self.messages.text(MsgId::RunEndText);
        self.row(Row::kind(end, &text, String::new()))?;
        for effect in deferred_effects {
            let label = self.messages.text(MsgId::RunLabelDeferred);
            let call = effect_call(effect, self.messages);
            self.row(Row::kind(label, &call, String::new()))?;
        }
        Ok(())
    }
}
