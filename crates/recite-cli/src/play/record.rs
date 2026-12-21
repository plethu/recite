//! `play --record`: a play whose answers become a fixture, asking only for what it can't answer.

use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use recite_config::{ProjectDiscoveryError, find_project_root};
use recite_core::{ChoiceId, EffectId, compiled::CompiledDialogue};
use recite_fixture::{Answers, FixtureDocument, FixtureError, PromptCardinality, RuntimeFixture};
use recite_runtime::ConditionValue;
use recite_runtime::preview::{
    PreviewConditionRequest, PreviewConditionRequestId, PreviewConditionResult, PreviewPrompt,
};
use recite_runtime::{DialogueEffectRequest, DialogueLine};

use crate::dialogue_locale::DialogueTraversalPreview;
use crate::error::{CliError, ProjectDefaultError};
use crate::fs::{display_path, named_scene, same_file, write_staged};
use crate::i18n::{Messages, MsgId};

use super::preview::{AtEnd, PreviewPlayUi, run_preview, run_preview_with};

pub(super) struct FixtureFile {
    path: PathBuf,
    fixture: RuntimeFixture,
}

impl FixtureFile {
    pub(super) fn open(path: PathBuf) -> Result<Self, CliError> {
        let fixture = RuntimeFixture::parse(&path, &saved_text(&path)?)?;
        Ok(Self { path, fixture })
    }

    /// The project folder to play when none is given: the fixture's own, or the one here for a
    /// fixture kept outside any project.
    pub(super) fn project(&self) -> Result<PathBuf, CliError> {
        let folder = self
            .path
            .ancestors()
            .skip(1)
            .find(|folder| folder.is_dir())
            .unwrap_or(Path::new("."));
        match find_project_root(folder) {
            Ok(root) => Ok(root),
            Err(ProjectDiscoveryError::NotFound { .. }) => Ok(PathBuf::from(".")),
            Err(source) => Err(CliError::ProjectDiscovery { source }),
        }
    }

    /// Refuses a play of another scene than the fixture's, which would move the fixture to it.
    /// `played` is the project scene the play starts, and `asset` the compiled asset played
    /// outside a project.
    pub(super) fn check_scene(
        &self,
        asset: Option<&Path>,
        block: &str,
        played: Option<&str>,
    ) -> Result<(), CliError> {
        let Some(scene) = self.fixture.scene() else {
            return Ok(());
        };
        if played == Some(scene) {
            return Ok(());
        }
        if let Some(asset) = asset {
            match named_scene(&self.path) {
                Ok(Some(named)) if named.block == block && same_file(&named.asset, asset) => {
                    return Ok(());
                }
                Err(CliError::ProjectDiscovery {
                    source: ProjectDiscoveryError::NotFound { .. },
                }) => return Ok(()),
                Err(error) => return Err(error),
                Ok(_) => {}
            }
        }
        Err(ProjectDefaultError::RecordOtherScene {
            fixture: display_path(&self.path),
            scene: scene.to_owned(),
            block: block.to_owned(),
        }
        .into())
    }

    pub(super) fn fixture(&self) -> &RuntimeFixture {
        &self.fixture
    }

    fn write(&self, scene: Option<&str>, take: &Take) -> Result<(), CliError> {
        // Read again, as the file may have been edited during the play.
        let mut document = FixtureDocument::parse(&self.path, &saved_text(&self.path)?)?;
        if let Some(scene) = scene {
            document.name_scene(scene);
        }
        document.list_replies(&take.replies);
        for (query, answers) in &take.conditions {
            document.answer_condition(query, answers);
        }
        if take.acknowledged {
            document.acknowledge_blocking();
        }
        if let Some(folder) = self.path.parent() {
            fs::create_dir_all(folder).map_err(|source| CliError::Write {
                path: folder.to_owned(),
                source,
            })?;
        }
        write_staged(&self.path, document.to_string().as_bytes())
    }
}

fn saved_text(path: &Path) -> Result<String, CliError> {
    match fs::read_to_string(path) {
        Ok(text) => Ok(text),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(String::new()),
        Err(source) => Err(CliError::Read {
            path: path.to_owned(),
            source,
        }),
    }
}

#[derive(Default)]
struct Take {
    conditions: Vec<(String, Vec<ConditionValue>)>,
    replies: Vec<ChoiceId>,
    acknowledged: bool,
}

impl Take {
    fn answer(&mut self, query: String, value: ConditionValue) {
        match self.conditions.iter_mut().find(|(key, _)| *key == query) {
            Some((_, answers)) => answers.push(value),
            None => self.conditions.push((query, vec![value])),
        }
    }

    fn retract(&mut self, query: &str) {
        if let Some((_, answers)) = self.conditions.iter_mut().find(|(key, _)| key == query) {
            answers.pop();
        }
    }
}

struct Asked {
    request: PreviewConditionRequestId,
    answered: bool,
}

pub(super) struct Recording<'f> {
    file: &'f FixtureFile,
    scene: Option<String>,
    /// The fixture's own answers; none once the player starts another take.
    replay: Option<Answers<'f>>,
    prompts: PromptCardinality<'f>,
    take: Take,
    asked: Option<Asked>,
    /// The replies the written take left out; none until a take reaches END.
    written: Option<Vec<String>>,
}

impl<'f> Recording<'f> {
    pub(super) fn new(
        file: &'f FixtureFile,
        scene: Option<String>,
        asset: &'f CompiledDialogue,
    ) -> Self {
        Self {
            file,
            scene,
            replay: Some(Answers::once_each(&file.fixture)),
            prompts: PromptCardinality::new(asset),
            take: Take::default(),
            asked: None,
            written: None,
        }
    }

    pub(super) fn report(
        &self,
        stderr: &mut dyn Write,
        messages: &Messages,
    ) -> Result<(), CliError> {
        let fixture = display_path(&self.file.path);
        let Some(unused) = &self.written else {
            let unwritten = messages.format(MsgId::PlayRecordUnfinished, [("fixture", fixture)]);
            writeln!(stderr, "{unwritten}")?;
            return Ok(());
        };
        writeln!(
            stderr,
            "{}",
            messages.format(MsgId::PlayRecorded, [("fixture", fixture.clone())])
        )?;
        if !unused.is_empty() {
            let dropped = messages.format(
                MsgId::CliFixtureRepliesDropped,
                [("fixture", fixture), ("replies", unused.join(", "))],
            );
            writeln!(stderr, "{dropped}")?;
        }
        Ok(())
    }

    fn replayed_condition(
        &mut self,
        request: &PreviewConditionRequest,
    ) -> Option<PreviewConditionResult> {
        let result = self.replay.as_mut()?.condition(request).ok()?;
        let fits = matches!(
            &result,
            PreviewConditionResult::Value(value)
                if value.kind() == request.query().expected_type()
        );
        fits.then_some(result)
    }

    fn replayed_reply(&mut self, prompt: &PreviewPrompt) -> Result<Option<ChoiceId>, CliError> {
        let Some(replay) = &mut self.replay else {
            return Ok(None);
        };
        match replay.reply(prompt, &self.prompts) {
            Ok(reply) => Ok(prompt
                .choices()
                .iter()
                .any(|choice| choice.id == reply && choice.availability.is_available())
                .then_some(reply)),
            Err(error @ FixtureError::MalformedAsset { .. }) => Err(error.into()),
            Err(_) => Ok(None),
        }
    }
}

pub(super) fn run_play<U: PreviewPlayUi>(
    asset: &CompiledDialogue,
    block: &str,
    dialogue_preview: Option<DialogueTraversalPreview<'_>>,
    recording: Option<&mut Recording<'_>>,
    ui: &mut U,
) -> Result<(), CliError> {
    let Some(recording) = recording else {
        return run_preview(asset, block, dialogue_preview, ui);
    };
    let inputs = recording.file.fixture.inputs(dialogue_preview);
    let mut ui = RecordingUi { recording, ui };
    run_preview_with(asset, block, dialogue_preview, inputs, &mut ui)
}

struct RecordingUi<'r, 'f, U> {
    recording: &'r mut Recording<'f>,
    ui: &'r mut U,
}

impl<U: PreviewPlayUi> PreviewPlayUi for RecordingUi<'_, '_, U> {
    fn messages(&self) -> &Messages {
        self.ui.messages()
    }

    fn start(&mut self, asset: &CompiledDialogue, block: &str) -> Result<(), CliError> {
        self.ui.start(asset, block)
    }

    fn line(&mut self, line: &DialogueLine) -> Result<(), CliError> {
        self.ui.line(line)
    }

    fn choice(&mut self, prompt: &PreviewPrompt) -> Result<ChoiceId, CliError> {
        let reply = match self.recording.replayed_reply(prompt)? {
            Some(reply) => {
                self.ui.replayed_choice(prompt, &reply)?;
                reply
            }
            None => self.ui.choice(prompt)?,
        };
        self.recording.take.replies.push(reply.clone());
        Ok(reply)
    }

    fn selected_choice(&mut self, choice_id: &ChoiceId) -> Result<(), CliError> {
        self.ui.selected_choice(choice_id)
    }

    /// Asked again for the same request, the scene has no arm for the last answer, so the player
    /// gives another.
    fn condition(
        &mut self,
        request: &PreviewConditionRequest,
    ) -> Result<PreviewConditionResult, CliError> {
        let recording = &mut *self.recording;
        let query = recite_fixture::condition_query(request);
        let replayed = match recording.asked.take() {
            Some(asked) if asked.request == request.id() => {
                if asked.answered {
                    recording.take.retract(&query);
                }
                None
            }
            _ => recording.replayed_condition(request),
        };
        let mut asked = Asked {
            request: request.id(),
            answered: false,
        };
        let result = match replayed {
            Some(result) => {
                self.ui.replayed_condition(request, &result)?;
                Ok(result)
            }
            None => self.ui.condition(request),
        };
        if let Ok(PreviewConditionResult::Value(value)) = &result {
            recording.take.answer(query, value.clone());
            asked.answered = true;
        }
        recording.asked = Some(asked);
        result
    }

    fn condition_result(
        &mut self,
        request: &PreviewConditionRequest,
        result: &PreviewConditionResult,
    ) -> Result<(), CliError> {
        self.ui.condition_result(request, result)
    }

    fn effect(&mut self, effect: &DialogueEffectRequest) -> Result<(), CliError> {
        self.ui.effect(effect)
    }

    fn acknowledge(&mut self, effect: &DialogueEffectRequest) -> Result<(), CliError> {
        self.recording.take.acknowledged = true;
        let replayed = self.recording.replay.as_ref();
        if replayed.is_some_and(Answers::acknowledges_blocking) {
            return Ok(());
        }
        self.ui.acknowledge(effect)
    }

    fn acknowledged(&mut self, effect_id: &EffectId) -> Result<(), CliError> {
        self.ui.acknowledged(effect_id)
    }

    fn deferred_effect_scheduled(
        &mut self,
        effect: &DialogueEffectRequest,
    ) -> Result<(), CliError> {
        self.ui.deferred_effect_scheduled(effect)
    }

    fn invalid_input(&mut self, message: String) -> Result<(), CliError> {
        self.ui.invalid_input(message)
    }

    fn end(&mut self, deferred_effects: &[DialogueEffectRequest]) -> Result<AtEnd, CliError> {
        let recording = &mut *self.recording;
        recording
            .file
            .write(recording.scene.as_deref(), &recording.take)?;
        recording.written = Some(
            recording
                .replay
                .as_ref()
                .map(Answers::unused_replies)
                .unwrap_or_default(),
        );
        self.ui.end(deferred_effects)
    }

    fn restart(&mut self, asset: &CompiledDialogue, block: &str) -> Result<(), CliError> {
        self.recording.replay = None;
        self.recording.take = Take::default();
        self.recording.asked = None;
        self.ui.restart(asset, block)
    }
}
