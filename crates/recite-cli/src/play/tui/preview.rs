use recite_core::{ChoiceId, EffectId, compiled::CompiledDialogue};
use recite_fixture::condition_query;
use recite_runtime::{
    ConditionExpectedType, ConditionValue, DialogueEffectRequest, DialogueLine,
    preview::{PreviewConditionRequest, PreviewConditionResult, PreviewPrompt},
};

use crate::error::CliError;
use crate::i18n::{Messages, MsgId};
use crate::runtime_format::format_effect_arguments;
use crate::tui::{Keymap, PromptMode, TextBuffer, TuiInteractionState};

use super::super::preview::{AtEnd, PreviewPlayUi};
use super::TuiPlayUi;
use super::choice::resolve_choice;
use super::state::{
    TuiDeferredEffectRow, TuiDeferredQueueState, TuiPrompt, TuiTranscriptEntry, TuiTranscriptKind,
    finished_interaction, initial_interaction,
};

pub(super) fn condition_prompt(
    expected_type: ConditionExpectedType,
    query: String,
    variants: Vec<String>,
    accepts_other_variants: bool,
    selected_bool_value: bool,
    keymap: Keymap,
) -> TuiPrompt {
    match expected_type {
        ConditionExpectedType::Bool => TuiPrompt::Condition {
            query,
            selected: selected_bool_value,
            interaction: initial_interaction(keymap),
        },
        ConditionExpectedType::Enum => TuiPrompt::EnumCondition {
            query,
            variants,
            accepts_other_variants,
            interaction: initial_interaction(keymap),
            input: TextBuffer::default(),
        },
    }
}

impl<B: ratatui::backend::Backend<Error: Send + Sync + 'static>> TuiPlayUi<'_, B> {
    pub(super) fn prepare_condition_prompt(
        &mut self,
        request: &PreviewConditionRequest,
        query: String,
    ) {
        let selected = self.condition_values.get(&query).copied().unwrap_or(true);
        self.state.prompt = condition_prompt(
            request.query().expected_type(),
            query,
            request.query().enum_variants().map(str::to_owned).collect(),
            request.query().accepts_other_variants(),
            selected,
            self.settings.keymap,
        );
        self.state.status.clear();
    }
}

impl<B: ratatui::backend::Backend<Error: Send + Sync + 'static>> PreviewPlayUi
    for TuiPlayUi<'_, B>
{
    fn messages(&self) -> &Messages {
        self.messages
    }

    fn start(&mut self, asset: &CompiledDialogue, block: &str) -> Result<(), CliError> {
        asset
            .header
            .asset_id
            .as_str()
            .clone_into(&mut self.state.asset);
        block.clone_into(&mut self.state.block);
        self.state.status = self.messages.text(MsgId::TuiReady);
        self.render()
    }

    fn line(&mut self, line: &DialogueLine) -> Result<(), CliError> {
        self.state.prompt = TuiPrompt::None;
        self.state.transcript.push(TuiTranscriptEntry {
            kind: TuiTranscriptKind::Line,
            id: Some(line.id.as_str().to_owned()),
            speaker: line
                .speaker
                .as_ref()
                .map(|speaker| speaker.as_str().to_owned()),
            text: line.text.clone(),
        });
        self.render()
    }

    fn choice(&mut self, prompt: &PreviewPrompt) -> Result<ChoiceId, CliError> {
        self.prepare_choice_prompt(prompt);
        let selection = self.read_choice_selection()?;
        resolve_choice(self.messages, selection, prompt)
    }

    fn replayed_choice(
        &mut self,
        prompt: &PreviewPrompt,
        _choice_id: &ChoiceId,
    ) -> Result<(), CliError> {
        self.prepare_choice_prompt(prompt);
        Ok(())
    }

    fn selected_choice(&mut self, choice_id: &ChoiceId) -> Result<(), CliError> {
        if let TuiPrompt::Choice {
            line: Some(line), ..
        } = &self.state.prompt
        {
            self.state.transcript.push(TuiTranscriptEntry {
                speaker: line.speaker.clone(),
                kind: TuiTranscriptKind::Prompt,
                id: Some(line.id.clone()),
                text: line.text.clone(),
            });
        }
        // The transcript shows what the player said, not only which ID they picked.
        let chosen = match &self.state.prompt {
            TuiPrompt::Choice { choices, .. } => choices
                .iter()
                .find(|choice| choice.id == choice_id.as_str())
                .map(|choice| choice.text.clone()),
            _ => None,
        }
        .unwrap_or_default();
        self.push(
            TuiTranscriptKind::Choice,
            Some(choice_id.as_str().to_owned()),
            chosen,
        )
    }

    fn condition(
        &mut self,
        request: &PreviewConditionRequest,
    ) -> Result<PreviewConditionResult, CliError> {
        let query = condition_query(request);
        self.prepare_condition_prompt(request, query.clone());
        match request.query().expected_type() {
            ConditionExpectedType::Enum => Ok(PreviewConditionResult::Value(
                ConditionValue::EnumVariant(self.read_enum_condition_variant()?),
            )),
            ConditionExpectedType::Bool => {
                let value = self.read_condition_selection()?;
                self.condition_values.insert(query, value);
                Ok(PreviewConditionResult::Value(ConditionValue::Bool(value)))
            }
        }
    }

    fn condition_result(
        &mut self,
        request: &PreviewConditionRequest,
        result: &PreviewConditionResult,
    ) -> Result<(), CliError> {
        let PreviewConditionResult::Value(value) = result else {
            return Ok(());
        };
        let query = condition_query(request);
        let value = match value {
            ConditionValue::Bool(value) => value.to_string(),
            ConditionValue::EnumVariant(value) => value.clone(),
        };
        self.push(TuiTranscriptKind::Condition, Some(query), value)
    }

    fn effect(&mut self, effect: &DialogueEffectRequest) -> Result<(), CliError> {
        let args = format_effect_arguments(&effect.args);
        self.state.prompt = TuiPrompt::Effect {
            id: effect.id.as_str().to_owned(),
            interaction: TuiInteractionState::new(PromptMode::Insert),
            input: TextBuffer::default(),
        };
        self.push(
            TuiTranscriptKind::Effect,
            Some(effect.id.as_str().to_owned()),
            self.messages.format(
                MsgId::TuiTranscriptEffectText,
                [
                    ("mode", effect.mode.to_string()),
                    ("function", effect.function.clone()),
                    ("args", args),
                ],
            ),
        )
    }

    fn acknowledge(&mut self, _effect: &DialogueEffectRequest) -> Result<(), CliError> {
        self.state.status.clear();
        self.read_effect_acknowledgement()
    }

    /// The acknowledgement completes its request's row, as `recite run` shows it.
    fn acknowledged(&mut self, effect_id: &EffectId) -> Result<(), CliError> {
        let completed = self.messages.text(MsgId::TuiTranscriptCompleted);
        let request = self.state.transcript.iter_mut().rev().find(|entry| {
            entry.kind == TuiTranscriptKind::Effect
                && entry.id.as_deref() == Some(effect_id.as_str())
        });
        if let Some(request) = request {
            request.text = format!("{}, {completed}", request.text);
            return self.render();
        }
        self.push(
            TuiTranscriptKind::Ack,
            Some(effect_id.as_str().to_owned()),
            completed,
        )
    }

    fn deferred_effect_scheduled(
        &mut self,
        effect: &DialogueEffectRequest,
    ) -> Result<(), CliError> {
        self.state.deferred_queue.push(TuiDeferredEffectRow {
            id: effect.id.as_str().to_owned(),
            function: effect.function.clone(),
            args: format_effect_arguments(&effect.args),
        });
        self.state.deferred_queue_state = Some(TuiDeferredQueueState::Scheduled);
        self.render()
    }

    fn end(&mut self, deferred_effects: &[DialogueEffectRequest]) -> Result<AtEnd, CliError> {
        self.state.deferred_queue = deferred_effects
            .iter()
            .map(|effect| TuiDeferredEffectRow {
                id: effect.id.as_str().to_owned(),
                function: effect.function.clone(),
                args: format_effect_arguments(&effect.args),
            })
            .collect();
        self.state.deferred_queue_state = Some(TuiDeferredQueueState::Ready);
        self.state.prompt = TuiPrompt::Finished {
            interaction: finished_interaction(),
        };
        self.push(TuiTranscriptKind::End, None, String::new())?;
        if !deferred_effects.is_empty() {
            self.state.transcript.push(TuiTranscriptEntry {
                speaker: None,
                kind: TuiTranscriptKind::Deferred,
                id: None,
                text: self.messages.text(MsgId::TuiTranscriptDeferredEffects),
            });
            for effect in deferred_effects {
                self.state.transcript.push(TuiTranscriptEntry {
                    speaker: None,
                    kind: TuiTranscriptKind::Deferred,
                    id: Some(effect.id.as_str().to_owned()),
                    text: self.messages.format(
                        MsgId::TuiTranscriptDeferredEffectText,
                        [
                            ("function", effect.function.clone()),
                            ("args", format_effect_arguments(&effect.args)),
                        ],
                    ),
                });
            }
            self.render()?;
        }
        self.state.status = self.messages.text(MsgId::TuiFinished);
        self.wait_at_end()
    }

    fn restart(&mut self, asset: &CompiledDialogue, block: &str) -> Result<(), CliError> {
        self.state.transcript.clear();
        self.state.deferred_queue.clear();
        self.state.deferred_queue_state = None;
        self.state.prompt = TuiPrompt::None;
        self.start(asset, block)
    }

    fn invalid_input(&mut self, message: String) -> Result<(), CliError> {
        self.state.status = self
            .messages
            .format(MsgId::PlayInvalidInput, [("message", message)]);
        self.render()
    }
}
