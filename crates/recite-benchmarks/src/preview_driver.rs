use std::hint::black_box;

use recite_core::ChoiceId;
use recite_runtime::preview::{
    PreviewConditionResult, PreviewEvent, PreviewOutput, PreviewPrompt, PreviewSession,
    PreviewStatus,
};

use crate::preview::{PreviewProject, PreviewTraversalShape};
use crate::{BenchmarkResult, error};

impl PreviewProject {
    /// Prepares a preview at its first prompt without selecting a choice.
    pub fn at_first_prompt(&self) -> BenchmarkResult<PreviewSession<'_>> {
        let mut preview = self.start()?;
        let mut output = preview.step(self.inputs());
        loop {
            let mut progressed = false;
            for event in output.events() {
                match event {
                    PreviewEvent::ConditionRequested(request) => {
                        let value = self
                            .runtime_fixture
                            .preview_condition_value(request.query())?;
                        output = resolve_condition(&mut preview, request.id(), value, self)?;
                        progressed = true;
                        break;
                    }
                    PreviewEvent::EffectRequested(effect)
                        if effect.mode == recite_runtime::EffectMode::Blocking =>
                    {
                        output = acknowledge_blocking(&mut preview, effect.id.clone())?;
                        progressed = true;
                        break;
                    }
                    PreviewEvent::Prompt(_) => return Ok(preview),
                    PreviewEvent::End { .. } => {
                        return Err(error("preview fixture ended before its first prompt"));
                    }
                    PreviewEvent::Error(preview_error) => {
                        return Err(error(format!("preview driver event: {preview_error}")));
                    }
                    _ => {}
                }
            }
            if !progressed {
                output = preview.step(self.inputs());
            }
        }
    }

    /// Advances through the first choice and its follow-up work, stopping at
    /// the next prompt or at the end boundary for snapshot evidence.
    pub fn after_first_choice(&self) -> BenchmarkResult<PreviewSession<'_>> {
        let mut preview = self.at_first_prompt()?;
        let prompt = match preview.state().status() {
            PreviewStatus::WaitingForChoice { prompt } => prompt.clone(),
            _ => return Err(error("preview did not reach its first choice")),
        };
        let choice_id = next_reply(&mut self.runtime_fixture.choice_ids(), &prompt)?;
        let mut output = preview.choose(choice_id, self.inputs());
        loop {
            let mut progressed = false;
            for event in output.events() {
                match event {
                    PreviewEvent::ConditionRequested(request) => {
                        let value = self
                            .runtime_fixture
                            .preview_condition_value(request.query())?;
                        output = resolve_condition(&mut preview, request.id(), value, self)?;
                        progressed = true;
                        break;
                    }
                    PreviewEvent::EffectRequested(effect)
                        if effect.mode == recite_runtime::EffectMode::Blocking =>
                    {
                        output = acknowledge_blocking(&mut preview, effect.id.clone())?;
                        progressed = true;
                        break;
                    }
                    PreviewEvent::Prompt(_) | PreviewEvent::End { .. } => return Ok(preview),
                    PreviewEvent::Error(preview_error) => {
                        return Err(error(format!("preview driver event: {preview_error}")));
                    }
                    _ => {}
                }
            }
            if !progressed {
                output = preview.step(self.inputs());
            }
        }
    }

    /// Drives a preview from its current boundary to `End`, retaining events
    /// only for parity assertions and other explicitly inspectable tests.
    pub fn collect_to_end(
        &self,
        preview: &mut PreviewSession<'_>,
    ) -> BenchmarkResult<Vec<PreviewEvent>> {
        let mut events = Vec::new();
        self.drive_to_end(preview, |output| {
            events.extend(output.events().iter().cloned());
        })?;
        Ok(events)
    }

    pub fn traversal_summary(
        &self,
        preview: &mut PreviewSession<'_>,
    ) -> BenchmarkResult<PreviewTraversalShape> {
        let mut event_count = 0;
        let mut output_count = 0;
        let mut event_hash = blake3::Hasher::new();
        let mut state_hash = blake3::Hasher::new();
        self.drive_to_end(preview, |output| {
            output_count += 1;
            crate::preview_hash::hash_output_state(output, &mut state_hash);
            for event in output.events() {
                event_count += 1;
                crate::preview_hash::hash_event(event, &mut event_hash);
            }
        })?;
        Ok(PreviewTraversalShape {
            event_count,
            output_count,
            event_hash: event_hash.finalize().to_hex().to_string(),
            state_hash: state_hash.finalize().to_hex().to_string(),
        })
    }

    pub fn full_traversal(&self) -> BenchmarkResult<PreviewTraversalShape> {
        let mut preview = self.start()?;
        self.traversal_summary(&mut preview)
    }

    /// Drives the complete preview while retaining only a black-box event sink
    /// and count. Evidence hashing belongs to [`Self::full_traversal`], not
    /// this traversal benchmark path.
    pub fn full_traversal_count(&self) -> BenchmarkResult<usize> {
        let mut preview = self.start()?;
        let mut event_count = 0;
        self.drive_to_end(&mut preview, |output| {
            for event in output.events() {
                black_box(event);
                event_count += 1;
            }
        })?;
        Ok(black_box(event_count))
    }

    fn drive_to_end(
        &self,
        preview: &mut PreviewSession<'_>,
        mut visit: impl FnMut(&PreviewOutput),
    ) -> BenchmarkResult<()> {
        let mut output = initial_output(preview, self)?;
        let mut replies = self.runtime_fixture.choice_ids();
        loop {
            visit(&output);
            let mut progressed = false;
            for event in output.events() {
                match event {
                    PreviewEvent::ConditionRequested(request) => {
                        let value = self
                            .runtime_fixture
                            .preview_condition_value(request.query())?;
                        output = resolve_condition(preview, request.id(), value, self)?;
                        progressed = true;
                        break;
                    }
                    PreviewEvent::Prompt(prompt) => {
                        let choice_id = next_reply(&mut replies, prompt)?;
                        output = preview.choose(choice_id, self.inputs());
                        progressed = true;
                        break;
                    }
                    PreviewEvent::EffectRequested(effect)
                        if effect.mode == recite_runtime::EffectMode::Blocking =>
                    {
                        output = acknowledge_blocking(preview, effect.id.clone())?;
                        progressed = true;
                        break;
                    }
                    PreviewEvent::End { .. } => return Ok(()),
                    PreviewEvent::Error(preview_error) => {
                        return Err(error(format!("preview driver event: {preview_error}")));
                    }
                    _ => {}
                }
            }
            if !progressed {
                output = preview.step(self.inputs());
            }
        }
    }
}

fn initial_output(
    preview: &mut PreviewSession<'_>,
    project: &PreviewProject,
) -> BenchmarkResult<recite_runtime::preview::PreviewOutput> {
    match preview.state().status() {
        PreviewStatus::Ready => Ok(preview.step(project.inputs())),
        PreviewStatus::WaitingForChoice { prompt } => {
            let choice = next_reply(&mut project.runtime_fixture.choice_ids(), prompt)?;
            Ok(preview.choose(choice, project.inputs()))
        }
        PreviewStatus::WaitingForEffect { effect } => {
            acknowledge_blocking(preview, effect.id.clone())
        }
        PreviewStatus::Ended => Err(error("preview was already ended")),
        PreviewStatus::WaitingForCondition { .. } => Err(error(
            "preview cannot drive a session with an unresolved condition",
        )),
        _ => Err(error(
            "preview status is not supported by the benchmark driver",
        )),
    }
}

fn resolve_condition(
    preview: &mut PreviewSession<'_>,
    request_id: recite_runtime::preview::PreviewConditionRequestId,
    value: recite_runtime::ConditionValue,
    project: &PreviewProject,
) -> BenchmarkResult<recite_runtime::preview::PreviewOutput> {
    Ok(preview.resolve(
        request_id,
        PreviewConditionResult::Value(value),
        project.inputs(),
    ))
}

fn acknowledge_blocking(
    preview: &mut PreviewSession<'_>,
    effect_id: recite_core::EffectId,
) -> BenchmarkResult<recite_runtime::preview::PreviewOutput> {
    Ok(preview.acknowledge(effect_id, recite_runtime::EffectAck::Completed))
}

/// The next listed choice that `prompt` offers. A restored session starts part-way down the list.
fn next_reply<'a>(
    replies: &mut impl Iterator<Item = &'a ChoiceId>,
    prompt: &PreviewPrompt,
) -> BenchmarkResult<ChoiceId> {
    replies
        .find(|reply| prompt.choices().iter().any(|choice| choice.id == **reply))
        .cloned()
        .ok_or_else(|| error("runtime fixture lists no choice for the preview prompt"))
}
